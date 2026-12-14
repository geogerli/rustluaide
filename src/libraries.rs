use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use axum::{Json, extract::State};
use serde::Serialize;
use walkdir::WalkDir;

use crate::{error::ApiResult, state::AppState};

/// Virtual path scheme for files that live outside the workspace. The rest is
/// `<group-id>/<relative path inside that library root>`.
pub const PREFIX: &str = "ext://";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile {
    pub path: String,
    pub name: String,
    pub rel: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGroup {
    pub id: String,
    pub name: String,
    pub root: String,
    pub files: Vec<LibraryFile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrariesResponse {
    pub groups: Vec<LibraryGroup>,
}

struct Root {
    id: String,
    name: String,
    path: PathBuf,
}

fn ignored_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "node_modules" | "target" | "__pycache__" | ".idea" | ".openidea" | "bin" | "lib" | "etc"
    ) || (name.starts_with('.') && name != ".lux")
}

fn add_root(roots: &mut Vec<Root>, seen: &mut HashSet<PathBuf>, id: String, name: String, path: PathBuf) {
    let Ok(canonical) = path.canonicalize() else { return };
    if !canonical.is_dir() || !seen.insert(canonical.clone()) {
        return;
    }
    roots.push(Root { id, name, path: canonical });
}

fn slug(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn path_dirs_from_templates(value: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for part in value.split(';') {
        let Some(pos) = part.find('?') else { continue };
        let dir = &part[..pos];
        let dir = dir.trim_end_matches('/').trim_end_matches('\\');
        if !dir.is_empty() {
            out.push(PathBuf::from(dir));
        }
    }
    out
}

fn interpreter_package_paths(interpreters: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for interpreter in interpreters {
        if interpreter.eq_ignore_ascii_case("builtin") || interpreter.is_empty() {
            continue;
        }
        let Ok(output) = Command::new(interpreter)
            .args(["-e", "print(package.path)"])
            .output()
        else {
            continue;
        };
        if output.status.success() {
            out.extend(path_dirs_from_templates(&String::from_utf8_lossy(&output.stdout)));
        }
    }
    out
}

fn collect_roots(workspace: &Path, interpreters: &[String]) -> Vec<Root> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();

    // package.path reported by real interpreters (most accurate).
    for dir in interpreter_package_paths(interpreters) {
        let name = format!("Lua · {}", dir.display());
        add_root(&mut roots, &mut seen, format!("sys-{}", slug(&dir.to_string_lossy())), name, dir);
    }
    for (key, paths) in [("LUA_PATH", std::env::var("LUA_PATH").ok()), ("LUA_CPATH", std::env::var("LUA_CPATH").ok())] {
        if let Some(value) = paths {
            for dir in path_dirs_from_templates(&value) {
                let id = format!("{}-{}", slug(key), slug(&dir.to_string_lossy()));
                add_root(&mut roots, &mut seen, id, format!("{key} · {}", dir.display()), dir);
            }
        }
    }
    for version in ["5.1", "5.2", "5.3", "5.4"] {
        for prefix in [
            "/usr/local/share/lua", "/usr/share/lua", "/usr/local/lib/lua", "/usr/lib/lua",
        ] {
            let dir = PathBuf::from(prefix).join(version);
            add_root(
                &mut roots, &mut seen,
                format!("sys-lua{}-{}", version.replace('.', ""), slug(prefix)),
                format!("Lua {version} · {}", dir.display()),
                dir,
            );
        }
    }
    for dir in ["/usr/local/share/luajit-2.1", "/usr/share/luajit-2.1"] {
        add_root(&mut roots, &mut seen, format!("sys-jit-{}", slug(dir)), format!("LuaJIT · {dir}"), PathBuf::from(dir));
    }

    // Lux project rock tree: .lux/<lua version>/<hash-name@version>/src
    let lux_root = workspace.join(".lux");
    if let Ok(versions) = std::fs::read_dir(&lux_root) {
        for version in versions.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
            if let Ok(rocks) = std::fs::read_dir(version.path()) {
                for rock in rocks.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
                    let src = rock.path().join("src");
                    let path = if src.is_dir() { src } else { rock.path() };
                    let name = rock.file_name().to_string_lossy().to_string();
                    add_root(
                        &mut roots, &mut seen,
                        format!("lux-{}", slug(&format!("{}-{}", version.file_name().to_string_lossy(), name))),
                        format!("lux · {name}"),
                        path,
                    );
                }
            }
        }
    }

    // Vendored / third-party libraries inside the workspace.
    for dir in ["lua_modules", "vendor", "deps", "rocks"] {
        let path = workspace.join(dir);
        add_root(&mut roots, &mut seen, format!("ws-{}", dir), format!("{dir}/ (workspace)"), path);
    }

    // Extra user-configured library roots (colon/semicolon separated).
    if let Ok(value) = std::env::var("LUAIDE_LIBRARY_PATHS") {
        for part in value.split(|c| c == ':' || c == ';').filter(|p| !p.trim().is_empty()) {
            let path = PathBuf::from(part.trim());
            add_root(&mut roots, &mut seen, format!("custom-{}", slug(part)), format!("Custom · {}", path.display()), path);
        }
    }

    roots
}

/// A declaration stub that only re-requires itself (common for language-server
/// ffi.lua / *.d.lua files). Loading it at runtime recurses through require.
fn is_self_require_stub(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let first = text.lines().next().unwrap_or("").trim();
    first.contains(&format!("require(\"{stem}\")"))
        || first.contains(&format!("require('{stem}')"))
        || first.contains(&format!("require [[{stem}]]"))
}

/// Language-server declaration stubs (`ffi_d.lua`, `*.d.lua`, or a file whose
/// first line just re-requires a built-in library). They must never be loaded
/// at runtime, and showing them as libraries only causes confusion.
fn is_declaration_stub(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    if name.ends_with("_d.lua") || name.ends_with(".d.lua") {
        return true;
    }
    if is_self_require_stub(path) {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let first = text.lines().next().unwrap_or("").trim();
    name.contains("ffi")
        && (first.contains("require(\"ffi\")") || first.contains("require('ffi')"))
}

fn collect_files(root: &Root) -> Vec<LibraryFile> {
    let mut files = Vec::new();
    for entry in WalkDir::new(&root.path)
        .max_depth(8)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            !ignored_dir(&e.file_name().to_string_lossy())
        })
        .flatten()
    {
        if files.len() >= 500 {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if !matches!(path.extension().and_then(|e| e.to_str()), Some("lua") | Some("luau")) {
            continue;
        }
        if is_declaration_stub(path) {
            continue;
        }
        let Ok(rel) = path.strip_prefix(&root.path) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        files.push(LibraryFile {
            path: format!("{PREFIX}{}/{}", root.id, rel),
            name: path.file_name().unwrap_or_default().to_string_lossy().to_string(),
            rel,
        });
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    files
}

fn interpreters_of(state: &AppState) -> Vec<String> {
    [state.config.lua_bin.clone(), state.config.luajit_bin.clone()]
        .into_iter()
        .filter(|value| !value.eq_ignore_ascii_case("builtin") && !value.is_empty())
        .collect()
}

/// Discover external libraries for the current workspace.
pub fn collect(state: &AppState) -> Vec<LibraryGroup> {
    let workspace = state.workspace();
    let interpreters = interpreters_of(state);
    let mut groups: Vec<LibraryGroup> = collect_roots(&workspace, &interpreters)
        .into_iter()
        .map(|root| {
            let files = collect_files(&root);
            LibraryGroup {
                id: root.id,
                name: root.name,
                root: root.path.to_string_lossy().to_string(),
                files,
            }
        })
        .filter(|group| !group.files.is_empty())
        .collect();
    groups.sort_by(|a, b| a.name.cmp(&b.name));
    groups
}

/// Read an `ext://` file, guarding against path traversal.
pub fn read(state: &AppState, path: &str) -> Result<String, String> {
    let rest = path.strip_prefix(PREFIX).ok_or("not an external library path")?;
    let (id, rel) = rest.split_once('/').ok_or("invalid external library path")?;
    if rel.contains("..") || rel.starts_with('/') {
        return Err("invalid external library path".into());
    }
    for group in collect(state) {
        if group.id != id {
            continue;
        }
        let root = PathBuf::from(&group.root);
        let full = root.join(rel);
        let Ok(canonical) = full.canonicalize() else { continue };
        if !canonical.starts_with(&root) {
            return Err("path outside library root".into());
        }
        return std::fs::read_to_string(&canonical).map_err(|e| e.to_string());
    }
    Err(format!("external library '{id}' not found"))
}

/// (virtual path, contents) for all external library files, used to extend the
/// symbol index, definitions and reference search.
pub fn external_sources(state: &AppState) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for group in collect(state) {
        let root = PathBuf::from(&group.root);
        for file in group.files {
            if out.len() >= 1200 {
                return out;
            }
            if let Ok(text) = std::fs::read_to_string(root.join(&file.rel)) {
                out.push((file.path, text));
            }
        }
    }
    out
}

pub async fn libraries(State(state): State<Arc<AppState>>) -> ApiResult<Json<LibrariesResponse>> {
    let groups = collect(&state);
    Ok(Json(LibrariesResponse { groups }))
}
