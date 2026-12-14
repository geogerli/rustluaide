use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, OnceLock},
};

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use walkdir::WalkDir;

use crate::{
    error::{ApiError, ApiResult},
    state::AppState,
    util::{
        is_ignored_dir, now_ms, rel_path, resolve_in_workspace, sha256_hex, workspace_key,
    },
};

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsInfo {
    pub backend: String,
    pub git_available: bool,
    pub is_git: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub commit_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEntry {
    pub path: String,
    pub status: String,
    pub staged: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatus {
    pub backend: String,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub entries: Vec<StatusEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: String,
    pub message: String,
    pub author: String,
    pub timestamp: i64,
    pub files: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffResponse {
    pub path: Option<String>,
    pub rev: Option<String>,
    pub diff: String,
}

// ---------------------------------------------------------------------------
// git
// ---------------------------------------------------------------------------

pub fn git_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        Command::new("git")
            .arg("--version")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    })
}

pub fn is_git_repo(workspace: &Path) -> bool {
    if !git_available() {
        return false;
    }
    Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn use_git(workspace: &Path) -> bool {
    is_git_repo(workspace)
}

fn git(workspace: &Path, args: &[&str]) -> Result<std::process::Output, ApiError> {
    Command::new("git")
        .arg("-C")
        .arg(workspace)
        .args(args)
        .output()
        .map_err(|e| ApiError::internal(format!("git failed: {e}")))
}

fn git_text(workspace: &Path, args: &[&str]) -> Result<String, ApiError> {
    let output = git(workspace, args)?;
    if !output.status.success() {
        return Err(ApiError::bad_request(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn git_branch(workspace: &Path) -> Option<String> {
    git_text(workspace, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "HEAD")
}

fn git_head(workspace: &Path) -> Option<String> {
    git_text(workspace, &["rev-parse", "--short", "HEAD"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn git_status(workspace: &Path) -> Result<Vec<StatusEntry>, ApiError> {
    let text = git_text(workspace, &["status", "--porcelain=v1", "-uall"])?;
    let mut entries = Vec::new();
    for line in text.lines() {
        if line.len() < 3 {
            continue;
        }
        let code = &line[..2];
        let mut path = line[3..].trim().to_string();
        if let Some((_, new)) = path.rsplit_once(" -> ") {
            path = new.to_string();
        }
        let x = code.chars().next().unwrap_or(' ');
        let y = code.chars().nth(1).unwrap_or(' ');
        let staged = x != ' ' && x != '?';
        let status = if code == "??" {
            "untracked"
        } else {
            let marker = if x != ' ' && x != '?' { x } else { y };
            match marker {
                'M' => "modified",
                'A' => "added",
                'D' => "deleted",
                'R' => "renamed",
                'C' => "copied",
                'U' => "conflicted",
                'T' => "modified",
                _ => "modified",
            }
        };
        entries.push(StatusEntry {
            path,
            status: status.into(),
            staged,
        });
    }
    Ok(entries)
}

fn git_log(workspace: &Path) -> Result<Vec<LogEntry>, ApiError> {
    let output = git(
        workspace,
        &[
            "log",
            "--max-count=100",
            "--date=unix",
            "--pretty=format:%H%x1f%an%x1f%at%x1f%s",
        ],
    )?;
    if !output.status.success() {
        // Empty repository (no commits yet).
        return Ok(Vec::new());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\u{1f}');
        let id = parts.next().unwrap_or_default().to_string();
        let author = parts.next().unwrap_or_default().to_string();
        let timestamp = parts.next().unwrap_or("0").parse().unwrap_or(0);
        let message = parts.next().unwrap_or_default().to_string();
        if !id.is_empty() {
            entries.push(LogEntry {
                id,
                message,
                author,
                timestamp,
                files: 0,
            });
        }
    }
    Ok(entries)
}

fn git_diff(workspace: &Path, path: Option<&str>, rev: Option<&str>) -> Result<String, ApiError> {
    let mut args: Vec<String> = Vec::new();
    match rev {
        Some(rev) => {
            args.push("show".into());
            args.push("--patch".into());
            args.push("--format=".into());
            args.push(rev.into());
            if let Some(path) = path {
                args.push("--".into());
                args.push(path.into());
            }
        }
        None => {
            args.push("diff".into());
            args.push("HEAD".into());
            args.push("--".into());
            if let Some(path) = path {
                args.push(path.into());
            }
        }
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let mut text = git_text(workspace, &refs)?;
    if text.trim().is_empty() && rev.is_none() {
        if let Some(path) = path {
            let resolved = resolve_in_workspace(workspace, path)?;
            if resolved.is_file() {
                let content = std::fs::read_to_string(&resolved).unwrap_or_default();
                text = line_diff("", &content, path);
            }
        }
    }
    Ok(truncate(text, 400_000))
}

// ---------------------------------------------------------------------------
// Built-in snapshot version control (redb)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinCommit {
    pub id: String,
    pub parent: Option<String>,
    pub message: String,
    pub timestamp: i64,
    pub files: usize,
    #[serde(default)]
    pub tree: BTreeMap<String, String>,
}

fn head_key(workspace: &Path) -> String {
    format!("vcs:head:{}", workspace_key(workspace))
}

fn list_key(workspace: &Path) -> String {
    format!("vcs:commits:{}", workspace_key(workspace))
}

fn commit_key(workspace: &Path, id: &str) -> String {
    format!("vcs:commit:{}:{}", workspace_key(workspace), id)
}

fn blob_key(sha: &str) -> String {
    format!("vcs:blob:{sha}")
}

fn head_commit(state: &AppState, workspace: &Path) -> Result<Option<BuiltinCommit>, ApiError> {
    let head: Option<String> = state.db.get_json(&head_key(workspace))?;
    match head {
        Some(id) => Ok(state.db.get_json(&commit_key(workspace, &id))?),
        None => Ok(None),
    }
}

fn commit_list(state: &AppState, workspace: &Path) -> Result<Vec<String>, ApiError> {
    Ok(state
        .db
        .get_json(&list_key(workspace))?
        .unwrap_or_default())
}

fn builtin_log(state: &AppState, workspace: &Path) -> Result<Vec<LogEntry>, ApiError> {
    let ids = commit_list(state, workspace)?;
    let mut out = Vec::new();
    for id in ids {
        if let Some(commit) = state.db.get_json::<BuiltinCommit>(&commit_key(workspace, &id))? {
            out.push(LogEntry {
                id: commit.id,
                message: commit.message,
                author: "local".into(),
                timestamp: commit.timestamp,
                files: commit.files,
            });
        }
    }
    Ok(out)
}

fn walk_workspace(workspace: &Path, data_dir: &Path) -> Vec<(String, PathBuf)> {
    let data_dir = data_dir.canonicalize().unwrap_or_else(|_| data_dir.to_path_buf());
    let mut files = Vec::new();
    for entry in WalkDir::new(workspace)
        .max_depth(16)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            let name = entry.file_name().to_string_lossy();
            if entry.file_type().is_dir() {
                if is_ignored_dir(&name) {
                    return false;
                }
                if entry.path().starts_with(&data_dir) {
                    return false;
                }
                true
            } else {
                entry.file_type().is_file()
            }
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy();
        if name.ends_with(".redb") || name.ends_with(".redb.lock") || name.ends_with(".tmp") {
            continue;
        }
        if entry.metadata().map(|m| m.len()).unwrap_or(0) > 8 * 1024 * 1024 {
            continue;
        }
        files.push((rel_path(workspace, path), path.to_path_buf()));
        if files.len() > 20_000 {
            break;
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn hash_workspace(workspace: &Path, data_dir: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (rel, path) in walk_workspace(workspace, data_dir) {
        if let Ok(bytes) = std::fs::read(&path) {
            out.insert(rel, sha256_hex(&bytes));
        }
    }
    out
}

fn builtin_status(state: &AppState, workspace: &Path) -> Result<Vec<StatusEntry>, ApiError> {
    let head = head_commit(state, workspace)?;
    let current = hash_workspace(workspace, &state.config.data_dir);
    let mut entries = Vec::new();
    match head {
        None => {
            for path in current.keys() {
                entries.push(StatusEntry {
                    path: path.clone(),
                    status: "untracked".into(),
                    staged: false,
                });
            }
        }
        Some(commit) => {
            for (path, sha) in &current {
                match commit.tree.get(path) {
                    None => entries.push(StatusEntry {
                        path: path.clone(),
                        status: "untracked".into(),
                        staged: false,
                    }),
                    Some(old) if old != sha => entries.push(StatusEntry {
                        path: path.clone(),
                        status: "modified".into(),
                        staged: false,
                    }),
                    _ => {}
                }
            }
            for path in commit.tree.keys() {
                if !current.contains_key(path) {
                    entries.push(StatusEntry {
                        path: path.clone(),
                        status: "deleted".into(),
                        staged: false,
                    });
                }
            }
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

fn builtin_commit(
    state: &AppState,
    workspace: &Path,
    message: &str,
) -> Result<BuiltinCommit, ApiError> {
    let head = head_commit(state, workspace)?;
    let mut tree = BTreeMap::new();
    let mut count = 0usize;
    for (rel, path) in walk_workspace(workspace, &state.config.data_dir) {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let sha = sha256_hex(&bytes);
        if state.db.get_bytes(&blob_key(&sha))?.is_none() {
            state.db.set_bytes(&blob_key(&sha), &bytes)?;
        }
        tree.insert(rel, sha);
        count += 1;
    }
    if let Some(head) = &head {
        if head.tree == tree {
            return Err(ApiError::bad_request("nothing to commit, working tree clean"));
        }
    }
    let timestamp = now_ms();
    let mut hasher_input = format!("{timestamp}\u{1f}{message}\u{1f}");
    for (path, sha) in &tree {
        hasher_input.push_str(path);
        hasher_input.push('\u{1f}');
        hasher_input.push_str(sha);
        hasher_input.push('\u{1f}');
    }
    let mut id = sha256_hex(hasher_input.as_bytes())[..12].to_string();
    let mut attempt = 0;
    while state
        .db
        .get_json::<BuiltinCommit>(&commit_key(workspace, &id))?
        .is_some()
    {
        attempt += 1;
        id = sha256_hex(format!("{hasher_input}{attempt}").as_bytes())[..12].to_string();
    }
    let commit = BuiltinCommit {
        id: id.clone(),
        parent: head.map(|c| c.id),
        message: if message.trim().is_empty() {
            "snapshot".into()
        } else {
            message.trim().to_string()
        },
        timestamp,
        files: count,
        tree,
    };
    state
        .db
        .set_json(&commit_key(workspace, &commit.id), &commit)?;
    state.db.set_json(&head_key(workspace), &commit.id)?;
    let mut list = commit_list(state, workspace)?;
    list.insert(0, commit.id.clone());
    state.db.set_json(&list_key(workspace), &list)?;
    Ok(commit)
}

fn builtin_diff(
    state: &AppState,
    workspace: &Path,
    path: Option<&str>,
    rev: Option<&str>,
) -> Result<String, ApiError> {
    let commit = match rev {
        Some(rev) => state
            .db
            .get_json::<BuiltinCommit>(&commit_key(workspace, rev))?
            .ok_or_else(|| ApiError::not_found("commit not found"))?,
        None => match head_commit(state, workspace)? {
            Some(commit) => commit,
            None => return Ok(String::new()),
        },
    };

    if let Some(path) = path {
        let old = match commit.tree.get(path) {
            Some(sha) => state
                .db
                .get_bytes(&blob_key(sha))?
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_default(),
            None => String::new(),
        };
        let resolved = resolve_in_workspace(workspace, path)?;
        let new = std::fs::read_to_string(&resolved).unwrap_or_default();
        return Ok(line_diff(&old, &new, path));
    }

    let mut diff = String::new();
    for (path, sha) in &commit.tree {
        let old = state
            .db
            .get_bytes(&blob_key(sha))?
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();
        let new = std::fs::read_to_string(workspace.join(path)).unwrap_or_default();
        if old != new {
            diff.push_str(&line_diff(&old, &new, path));
            if diff.len() > 300_000 {
                diff.push_str("\n... diff truncated ...\n");
                break;
            }
        }
    }
    Ok(diff)
}

fn builtin_restore(
    state: &AppState,
    workspace: &Path,
    rev: Option<&str>,
    path: Option<&str>,
) -> Result<usize, ApiError> {
    let commit = match rev {
        Some(rev) => state
            .db
            .get_json::<BuiltinCommit>(&commit_key(workspace, rev))?
            .ok_or_else(|| ApiError::not_found("commit not found"))?,
        None => head_commit(state, workspace)?
            .ok_or_else(|| ApiError::bad_request("no commits yet"))?,
    };
    let mut restored = 0usize;
    let targets: Vec<(String, String)> = match path {
        Some(path) => match commit.tree.get(path) {
            Some(sha) => vec![(path.to_string(), sha.clone())],
            None => return Err(ApiError::not_found("file is not part of this commit")),
        },
        None => commit
            .tree
            .iter()
            .map(|(p, sha)| (p.clone(), sha.clone()))
            .collect(),
    };
    for (rel, sha) in targets {
        let Some(bytes) = state.db.get_bytes(&blob_key(&sha))? else {
            continue;
        };
        let resolved = resolve_in_workspace(workspace, &rel)?;
        if let Some(parent) = resolved.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&resolved, bytes)?;
        restored += 1;
    }
    state.intel.invalidate();
    Ok(restored)
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn line_diff(old: &str, new: &str, path: &str) -> String {
    let old: String = old.chars().take(200_000).collect();
    let new: String = new.chars().take(200_000).collect();
    similar::TextDiff::from_lines(&old, &new)
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string()
}

fn truncate(mut text: String, limit: usize) -> String {
    if text.len() > limit {
        text.truncate(limit);
        text.push_str("\n... diff truncated ...\n");
    }
    text
}

static CONFIGURED_BACKEND: OnceLock<String> = OnceLock::new();

/// Called once at startup from `luaide.toml` (after environment overrides).
pub fn configure_backend(backend: &str) {
    let _ = CONFIGURED_BACKEND.set(backend.to_ascii_lowercase());
}

pub fn active_backend(workspace: &Path) -> &'static str {
    backend(workspace)
}

fn backend(workspace: &Path) -> &'static str {
    match CONFIGURED_BACKEND.get().map(|value| value.as_str()) {
        Some("builtin") => "builtin",
        Some("git") if git_available() => "git",
        Some("git") => "builtin",
        _ if use_git(workspace) => "git",
        _ => "builtin",
    }
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn info(State(state): State<Arc<AppState>>) -> ApiResult<Json<VcsInfo>> {
    let workspace = state.workspace();
    let backend = backend(&workspace).to_string();
    let (branch, head, commit_count) = if backend == "git" {
        (
            git_branch(&workspace),
            git_head(&workspace),
            git_log(&workspace).map(|l| l.len()).unwrap_or(0),
        )
    } else {
        let head = head_commit(&state, &workspace)?.map(|c| c.id);
        let count = commit_list(&state, &workspace)?.len();
        (None, head, count)
    };
    Ok(Json(VcsInfo {
        backend,
        git_available: git_available(),
        is_git: is_git_repo(&workspace),
        branch,
        head,
        commit_count,
    }))
}

pub async fn status(State(state): State<Arc<AppState>>) -> ApiResult<Json<VcsStatus>> {
    let state2 = state.clone();
    let workspace = state.workspace();
    let result = tokio::task::spawn_blocking(move || {
        let backend = backend(&workspace).to_string();
        if backend == "git" {
            let entries = git_status(&workspace)?;
            Ok::<_, ApiError>(VcsStatus {
                backend,
                branch: git_branch(&workspace),
                head: git_head(&workspace),
                entries,
            })
        } else {
            let entries = builtin_status(&state2, &workspace)?;
            let head = head_commit(&state2, &workspace)?.map(|c| c.id);
            Ok(VcsStatus {
                backend,
                branch: None,
                head,
                entries,
            })
        }
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))??;
    Ok(Json(result))
}

pub async fn log(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<LogEntry>>> {
    let state2 = state.clone();
    let workspace = state.workspace();
    let entries = tokio::task::spawn_blocking(move || {
        if backend(&workspace) == "git" {
            git_log(&workspace)
        } else {
            builtin_log(&state2, &workspace)
        }
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))??;
    Ok(Json(entries))
}

#[derive(Debug, Deserialize)]
pub struct DiffQuery {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub rev: Option<String>,
}

pub async fn diff(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DiffQuery>,
) -> ApiResult<Json<DiffResponse>> {
    let state2 = state.clone();
    let workspace = state.workspace();
    let path = query.path.clone();
    let rev = query.rev.clone();
    let response_path = path.clone();
    let response_rev = rev.clone();
    let diff = tokio::task::spawn_blocking(move || {
        if backend(&workspace) == "git" {
            git_diff(&workspace, path.as_deref(), rev.as_deref())
        } else {
            builtin_diff(&state2, &workspace, path.as_deref(), rev.as_deref())
        }
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))??;
    Ok(Json(DiffResponse {
        path: response_path,
        rev: response_rev,
        diff,
    }))
}

#[derive(Debug, Deserialize)]
pub struct CommitRequest {
    #[serde(default)]
    pub message: String,
}

pub async fn commit(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CommitRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let state2 = state.clone();
    let workspace = state.workspace();
    let message = if request.message.trim().is_empty() {
        "snapshot".to_string()
    } else {
        request.message.trim().to_string()
    };
    let result = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, ApiError> {
        if backend(&workspace) == "git" {
            git_text(&workspace, &["add", "-A"])?;
            let output = Command::new("git")
                .arg("-C")
                .arg(&workspace)
                .args([
                    "-c",
                    "user.name=LuaIDE",
                    "-c",
                    "user.email=luaide@localhost",
                    "commit",
                    "-m",
                    &message,
                ])
                .output()
                .map_err(|e| ApiError::internal(format!("git commit failed: {e}")))?;
            if !output.status.success() {
                return Err(ApiError::bad_request(format!(
                    "git commit: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                )));
            }
            let head = git_head(&workspace);
            Ok(json!({"ok": true, "backend": "git", "id": head}))
        } else {
            let commit = builtin_commit(&state2, &workspace, &message)?;
            Ok(json!({
                "ok": true,
                "backend": "builtin",
                "id": commit.id,
                "files": commit.files,
            }))
        }
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))??;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
pub struct RestoreRequest {
    #[serde(default)]
    pub rev: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
}

pub async fn restore(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RestoreRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let state2 = state.clone();
    let workspace = state.workspace();
    let rev = request.rev.clone();
    let path = request.path.clone();
    let result = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, ApiError> {
        if backend(&workspace) == "git" {
            match (&rev, &path) {
                (Some(rev), Some(path)) => {
                    let content = git_text(&workspace, &["show", &format!("{rev}:{path}")])?;
                    let resolved = resolve_in_workspace(&workspace, path)?;
                    std::fs::write(resolved, content)?;
                    Ok(json!({"ok": true, "restored": 1}))
                }
                (None, Some(path)) => {
                    git_text(&workspace, &["checkout", "--", path])?;
                    Ok(json!({"ok": true, "restored": 1}))
                }
                _ => Err(ApiError::bad_request(
                    "restoring a whole commit is only supported by the built-in backend",
                )),
            }
        } else {
            let restored =
                builtin_restore(&state2, &workspace, rev.as_deref(), path.as_deref())?;
            Ok(json!({"ok": true, "restored": restored}))
        }
    })
    .await
    .map_err(|e| ApiError::internal(e.to_string()))??;
    Ok(Json(result))
}

pub fn router() -> axum::Router<Arc<AppState>> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/vcs/info", get(info))
        .route("/vcs/status", get(status))
        .route("/vcs/log", get(log))
        .route("/vcs/diff", get(diff))
        .route("/vcs/commit", post(commit))
        .route("/vcs/restore", post(restore))
}
