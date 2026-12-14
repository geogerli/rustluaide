use std::{path::PathBuf, sync::Arc};

use axum::{Json, extract::State};
use serde_json::{Value, json};
use serde::{Deserialize, Serialize};

use crate::{error::ApiResult, state::AppState, vcs};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub workspace: String,
    pub interpreter_lua: String,
    pub interpreter_luajit: String,
    pub stop_on_entry: bool,
    pub theme: String,
    pub font_size: u32,
    pub tab_size: u32,
    pub recent: Vec<String>,
    pub git_available: bool,
    pub vcs_backend: String,
    pub debug_mode: String,
    pub config_path: String,
    pub embed_frontend: bool,
}

fn read_settings(state: &AppState) -> SettingsView {
    let workspace = state.workspace();
    let recent: Vec<String> = state
        .db
        .get_json("settings.recentWorkspaces")
        .ok()
        .flatten()
        .unwrap_or_default();
    SettingsView {
        workspace: workspace.to_string_lossy().to_string(),
        interpreter_lua: state
            .get_string("settings.interpreterLua")
            .unwrap_or_else(|| state.config.lua_bin.clone()),
        interpreter_luajit: state
            .get_string("settings.interpreterLuajit")
            .unwrap_or_else(|| state.config.luajit_bin.clone()),
        stop_on_entry: state
            .db
            .get_json::<bool>("settings.stopOnEntry")
            .ok()
            .flatten()
            .unwrap_or(state.config.stop_on_entry),
        theme: state
            .get_string("settings.theme")
            .unwrap_or_else(|| state.config.ui_theme.clone()),
        font_size: state
            .db
            .get_json::<u32>("settings.fontSize")
            .ok()
            .flatten()
            .unwrap_or(state.config.ui_font_size),
        tab_size: state.config.ui_tab_size,
        recent,
        git_available: vcs::git_available(),
        vcs_backend: vcs::active_backend(&workspace).into(),
        debug_mode: state.config.debug_mode.clone(),
        config_path: state.config.config_source(),
        embed_frontend: state.config.embed_frontend,
    }
}

fn remember_workspace(state: &AppState, path: &str) {
    let mut recent: Vec<String> = state
        .db
        .get_json("settings.recentWorkspaces")
        .ok()
        .flatten()
        .unwrap_or_default();
    recent.retain(|item| item != path);
    recent.insert(0, path.to_string());
    recent.truncate(12);
    let _ = state.db.set_json("settings.recentWorkspaces", &recent);
}

pub async fn get_settings(State(state): State<Arc<AppState>>) -> ApiResult<Json<SettingsView>> {
    Ok(Json(read_settings(&state)))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    #[serde(default)]
    pub workspace: Option<String>,
    #[serde(default)]
    pub interpreter_lua: Option<String>,
    #[serde(default)]
    pub interpreter_luajit: Option<String>,
    #[serde(default)]
    pub stop_on_entry: Option<bool>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub font_size: Option<u32>,
}

pub async fn update_settings(
    State(state): State<Arc<AppState>>,
    Json(request): Json<UpdateSettings>,
) -> ApiResult<Json<SettingsView>> {
    if let Some(workspace) = request.workspace.filter(|w| !w.trim().is_empty()) {
        let path = PathBuf::from(&workspace);
        state.set_workspace(&path)?;
        remember_workspace(&state, &workspace);
    }
    if let Some(value) = request.interpreter_lua {
        state.set_string("settings.interpreterLua", &value)?;
    }
    if let Some(value) = request.interpreter_luajit {
        state.set_string("settings.interpreterLuajit", &value)?;
    }
    if let Some(value) = request.stop_on_entry {
        state.db.set_json("settings.stopOnEntry", &value)?;
    }
    if let Some(value) = request.theme {
        state.set_string("settings.theme", &value)?;
    }
    if let Some(value) = request.font_size {
        state.db.set_json("settings.fontSize", &value)?;
    }
    Ok(Json(read_settings(&state)))
}

#[derive(Debug, Deserialize)]
pub struct OpenWorkspace {
    pub path: String,
}

pub async fn open(
    State(state): State<Arc<AppState>>,
    Json(request): Json<OpenWorkspace>,
) -> ApiResult<Json<SettingsView>> {
    let canonical = state.set_workspace(&PathBuf::from(&request.path))?;
    remember_workspace(&state, &canonical.to_string_lossy());
    Ok(Json(read_settings(&state)))
}

pub async fn recent(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<String>>> {
    let recent: Vec<String> = state
        .db
        .get_json("settings.recentWorkspaces")
        .ok()
        .flatten()
        .unwrap_or_default();
    Ok(Json(recent))
}

/// Effective startup configuration (after TOML + environment layering).
pub async fn config(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let config = &state.config;
    Ok(Json(json!({
        "configPath": config.config_source(),
        "addr": config.addr.to_string(),
        "workspace": config.default_workspace.to_string_lossy(),
        "staticDir": config.static_dir.to_string_lossy(),
        "dataDir": config.data_dir.to_string_lossy(),
        "interpreterLua": config.lua_bin,
        "interpreterLuajit": config.luajit_bin,
        "shell": config.shell,
        "debugMode": config.debug_mode,
        "stopOnEntry": config.stop_on_entry,
        "countHook": config.count_hook,
        "vcsBackend": config.vcs_backend,
        "theme": config.ui_theme,
        "fontSize": config.ui_font_size,
        "tabSize": config.ui_tab_size,
        "embedFrontend": config.embed_frontend,
        "engine": crate::run::engine_name(),
    })))
}

pub fn router() -> axum::Router<Arc<AppState>> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/settings", get(get_settings).put(update_settings))
        .route("/workspaces/open", post(open))
        .route("/workspaces/recent", get(recent))
        .route("/config", get(config))
}
