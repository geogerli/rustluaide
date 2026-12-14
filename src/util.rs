use std::{
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

/// Directories that are never walked, indexed or versioned.
pub const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".luaide",
    ".cache",
    ".lux",
    ".openidea",
];

pub fn is_ignored_dir(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

pub fn language_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "lua" => "lua",
        "md" => "markdown",
        "json" => "json",
        "toml" => "toml",
        "sh" => "shell",
        "c" | "h" => "c",
        "rs" => "rust",
        _ => "plaintext",
    }
}

/// Lexical normalisation (`.` / `..` removal) without touching the filesystem.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Resolve a path coming from the client and guarantee it stays inside the
/// workspace, following symlinks for existing paths.
pub fn resolve_in_workspace(root: &Path, requested: &str) -> Result<PathBuf> {
    let root = root.canonicalize().context("workspace is unavailable")?;
    let requested = requested.trim();
    if requested.is_empty() || requested == "." || requested == "/" {
        return Ok(root);
    }
    let raw = Path::new(requested);
    let joined = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        root.join(raw)
    };
    let joined = normalize(&joined);

    let resolved = if joined.exists() {
        joined.canonicalize().context("path cannot be resolved")?
    } else {
        let parent = joined
            .parent()
            .context("path has no parent")?
            .canonicalize()
            .context("parent directory does not exist")?;
        match joined.file_name() {
            Some(name) => parent.join(name),
            None => parent,
        }
    };

    if !resolved.starts_with(&root) {
        anyhow::bail!("path escapes the workspace: {requested}");
    }
    Ok(resolved)
}

/// Human friendly workspace-relative path.
pub fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

pub fn workspace_key(root: &Path) -> String {
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
    hex::encode(&digest[..8])
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Restrict a directory listing to one level, used by the workspace picker.
pub fn list_subdirs(path: &Path) -> Result<Vec<DirEntryInfo>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(path).with_context(|| format!("reading {}", path.display()))? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') && name != ".config" {
            continue;
        }
        if is_ignored_dir(&name) {
            continue;
        }
        out.push(DirEntryInfo {
            name,
            path: entry.path().to_string_lossy().to_string(),
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

#[derive(Debug, serde::Serialize)]
pub struct DirEntryInfo {
    pub name: String,
    pub path: String,
}

/// Prevent `require("ffi")` from loading a same-named `ffi.lua` declaration
/// stub in package.path. Such stubs call `require("ffi")` on their first line,
/// which recursively requires itself and overflows the C stack. On VMs without
/// a built-in FFI library we install a preload entry that fails with a clear
/// message instead; on LuaJIT builds the real preload entry wins.
pub fn guard_ffi(lua: &mlua::Lua) {
    let hint = if cfg!(feature = "luajit") {
        "This binary embeds LuaJIT, but this VM was started without the FFI library."
    } else {
        "ffi requires LuaJIT; rebuild with ./build.sh --lua luajit, or set an external LuaJIT via [interpreters].luajit / --luajit."
    };
    let code = format!(
        r#"
        if not (package.loaded and package.loaded["ffi"])
           and not (package.preload and package.preload["ffi"]) then
          package.preload["ffi"] = function()
            error({hint} .. " (" .. _VERSION .. ") Declaration stubs such as " ..
                  "ffi_d.lua must not be loaded at runtime.", 2)
          end
        end
        "#,
        hint = mlua_quote(hint),
    );
    let _ = lua.load(&code).set_name("=ffi-guard").exec();
}

/// Quote a Rust string as a Lua string literal.
fn mlua_quote(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}
