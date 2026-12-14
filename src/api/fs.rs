use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};

use crate::{
    error::{ApiError, ApiResult},
    state::AppState,
    util::{is_ignored_dir, language_for, list_subdirs, rel_path, resolve_in_workspace},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: i64,
}

#[derive(Debug, Deserialize)]
pub struct PathQuery {
    #[serde(default)]
    pub path: Option<String>,
}

pub async fn tree(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PathQuery>,
) -> ApiResult<Json<Vec<Entry>>> {
    let workspace = state.workspace();
    let dir = resolve_in_workspace(&workspace, query.path.as_deref().unwrap_or(""))?;
    if !dir.is_dir() {
        return Err(ApiError::bad_request("not a directory"));
    }
    let mut entries = Vec::new();
    for item in std::fs::read_dir(&dir)? {
        let item = item?;
        let name = item.file_name().to_string_lossy().to_string();
        let metadata = item.metadata()?;
        let is_dir = metadata.is_dir();
        if is_dir && is_ignored_dir(&name) {
            continue;
        }
        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        entries.push(Entry {
            name,
            path: rel_path(&workspace, &item.path()),
            is_dir,
            size: metadata.len(),
            modified,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(Json(entries))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    pub path: String,
    pub content: String,
    pub language: String,
    pub size: u64,
    pub modified: i64,
}

pub async fn read_file(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PathQuery>,
) -> ApiResult<Json<FileContent>> {
    let workspace = state.workspace();
    let path = query.path.as_deref().unwrap_or("");
    if path.starts_with(crate::libraries::PREFIX) {
        let content = crate::libraries::read(&state, path).map_err(ApiError::bad_request)?;
        return Ok(Json(FileContent {
            path: path.to_string(),
            size: content.len() as u64,
            content,
            language: "lua".into(),
            modified: 0,
        }));
    }
    let resolved = resolve_in_workspace(&workspace, path)?;
    if !resolved.is_file() {
        return Err(ApiError::not_found(format!("file not found: {path}")));
    }
    let metadata = std::fs::metadata(&resolved)?;
    if metadata.len() > 16 * 1024 * 1024 {
        return Err(ApiError::bad_request("file is too large to edit"));
    }
    let bytes = std::fs::read(&resolved)?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Err(ApiError::bad_request("binary file cannot be opened in the editor"));
    }
    let modified = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Ok(Json(FileContent {
        path: rel_path(&workspace, &resolved),
        content: String::from_utf8_lossy(&bytes).to_string(),
        language: language_for(&resolved).to_string(),
        size: metadata.len(),
        modified,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRequest {
    pub path: String,
    pub content: String,
}

pub async fn save_file(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SaveRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.path.starts_with(crate::libraries::PREFIX) {
        return Err(ApiError::bad_request("external library files are read-only"));
    }
    let workspace = state.workspace();
    let resolved = resolve_in_workspace(&workspace, &request.path)?;
    if let Some(parent) = resolved.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut temp_name = resolved.clone().into_os_string();
    temp_name.push(".tmp");
    let temp = PathBuf::from(temp_name);
    std::fs::write(&temp, request.content.as_bytes())?;
    std::fs::rename(&temp, &resolved)?;
    state.intel.invalidate();
    Ok(Json(serde_json::json!({
        "ok": true,
        "path": rel_path(&workspace, &resolved),
        "size": request.content.len(),
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequest {
    pub path: String,
    #[serde(default)]
    pub kind: Option<String>,
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let workspace = state.workspace();
    let resolved = resolve_in_workspace(&workspace, &request.path)?;
    if resolved.exists() {
        return Err(ApiError::bad_request("path already exists"));
    }
    let kind = request.kind.unwrap_or_else(|| "file".into());
    if kind == "dir" {
        std::fs::create_dir_all(&resolved)?;
    } else {
        if let Some(parent) = resolved.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&resolved, b"")?;
    }
    state.intel.invalidate();
    Ok(Json(serde_json::json!({
        "ok": true,
        "path": rel_path(&workspace, &resolved),
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameRequest {
    pub from: String,
    pub to: String,
}

pub async fn rename(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RenameRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let workspace = state.workspace();
    let from = resolve_in_workspace(&workspace, &request.from)?;
    let to = resolve_in_workspace(&workspace, &request.to)?;
    if !from.exists() {
        return Err(ApiError::not_found("source does not exist"));
    }
    if to.exists() {
        return Err(ApiError::bad_request("destination already exists"));
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&from, &to)?;
    state.intel.invalidate();
    Ok(Json(serde_json::json!({
        "ok": true,
        "path": rel_path(&workspace, &to),
    })))
}

#[derive(Debug, Deserialize)]
pub struct DeleteRequest {
    pub path: String,
}

pub async fn delete(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DeleteRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let workspace = state.workspace();
    let resolved = resolve_in_workspace(&workspace, &request.path)?;
    if resolved == workspace {
        return Err(ApiError::bad_request("refusing to delete the workspace"));
    }
    if resolved.is_dir() {
        std::fs::remove_dir_all(&resolved)?;
    } else if resolved.exists() {
        std::fs::remove_file(&resolved)?;
    }
    state.intel.invalidate();
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub path: String,
    pub line: u32,
    pub preview: String,
}

pub async fn search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<Vec<SearchHit>>> {
    let workspace = state.workspace();
    let needle = query.q.trim().to_lowercase();
    if needle.len() < 2 {
        return Ok(Json(Vec::new()));
    }
    let limit = query.limit.unwrap_or(200).min(1000);
    let hits = tokio::task::spawn_blocking(move || search_workspace(&workspace, &needle, limit))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(hits))
}

fn search_workspace(workspace: &Path, needle: &str, limit: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    let mut visited = 0usize;
    for entry in walkdir::WalkDir::new(workspace)
        .max_depth(12)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().is_dir() {
                !is_ignored_dir(&name)
            } else {
                entry.file_type().is_file()
            }
        })
        .flatten()
    {
        if hits.len() >= limit || visited > 20_000 {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "lua" | "md" | "txt" | "json" | "toml" | "sh" | "c" | "h" | "rs") {
            continue;
        }
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if size > 1024 * 1024 {
            continue;
        }
        visited += 1;
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        for (index, line) in content.lines().enumerate() {
            if line.to_lowercase().contains(needle) {
                let preview: String = line.trim().chars().take(200).collect();
                hits.push(SearchHit {
                    path: rel_path(workspace, path),
                    line: index as u32 + 1,
                    preview,
                });
                if hits.len() >= limit {
                    break;
                }
            }
        }
    }
    hits
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFiles {
    pub files: Vec<String>,
}

pub async fn all_files(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<WorkspaceFiles>> {
    let workspace = state.workspace();
    let files = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        for entry in walkdir::WalkDir::new(&workspace)
            .max_depth(16)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                let name = entry.file_name().to_string_lossy();
                if entry.file_type().is_dir() {
                    !is_ignored_dir(&name)
                } else {
                    entry.file_type().is_file()
                }
            })
            .flatten()
        {
            if out.len() > 6000 {
                break;
            }
            if entry.file_type().is_file() {
                out.push(rel_path(&workspace, entry.path()));
            }
        }
        out.sort();
        out
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(WorkspaceFiles { files }))
}

#[derive(Debug, Deserialize)]
pub struct BrowseQuery {
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseResult {
    pub path: String,
    pub parent: Option<String>,
    pub dirs: Vec<crate::util::DirEntryInfo>,
}

pub async fn browse(
    State(state): State<Arc<AppState>>,
    Query(query): Query<BrowseQuery>,
) -> ApiResult<Json<BrowseResult>> {
    let requested = query
        .path
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.workspace());
    let path = requested
        .canonicalize()
        .map_err(|e| ApiError::bad_request(format!("cannot open {}: {e}", requested.display())))?;
    let parent = path.parent().map(|p| p.to_string_lossy().to_string());
    let dirs = list_subdirs(&path)?;
    Ok(Json(BrowseResult {
        path: path.to_string_lossy().to_string(),
        parent,
        dirs,
    }))
}

pub fn router() -> axum::Router<Arc<AppState>> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/tree", get(tree))
        .route("/file", get(read_file).put(save_file))
        .route("/fs/create", post(create))
        .route("/fs/rename", post(rename))
        .route("/fs/delete", post(delete))
        .route("/fs/browse", get(browse))
        .route("/search", get(search))
        .route("/files", get(all_files))
}
