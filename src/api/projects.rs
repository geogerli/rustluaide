use std::sync::Arc;

use axum::{Json, extract::State, routing::{get, post}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{error::{ApiError, ApiResult}, lux, state::AppState};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LuxInfo {
    pub available: bool,
    pub version: Option<String>,
    pub is_lux_project: bool,
    pub tree: String,
    pub cli: String,
}

pub async fn lux_info(State(state): State<Arc<AppState>>) -> ApiResult<Json<LuxInfo>> {
    let workspace = state.workspace();
    Ok(Json(LuxInfo {
        available: true,
        version: Some(format!("built-in {}", lux::VERSION)),
        is_lux_project: workspace.join("lux.toml").is_file(),
        tree: workspace.join(".lux").to_string_lossy().to_string(),
        cli: "luaide lux".into(),
    }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProject {
    pub parent: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub maintainer: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub lua_versions: Option<String>,
    #[serde(default)]
    pub main: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateResult {
    pub ok: bool,
    pub path: String,
    pub output: String,
}

/// Create a new Lua project with the built-in Lux implementation (`luaide lux new`).
pub async fn create_project(
    State(_state): State<Arc<AppState>>,
    Json(request): Json<CreateProject>,
) -> ApiResult<Json<Value>> {
    let name = request.name.trim().to_string();
    let options = lux::NewProjectOptions {
        parent: request.parent.trim().into(),
        directory: name.clone(),
        name,
        description: request.description.unwrap_or_else(|| "A Lua project".into()),
        license: request.license.unwrap_or_else(|| "MIT".into()),
        maintainer: request.maintainer.unwrap_or_else(|| "local".into()),
        labels: request.labels,
        lua_versions: request.lua_versions.unwrap_or_else(|| ">=5.1".into()),
        main: request.main.unwrap_or_else(|| "src".into()),
    };
    let path = lux::create(&options)
        .map_err(|err| ApiError::bad_request(format!("{err:#}")))?;
    Ok(Json(json!(CreateResult {
        ok: true,
        path: path.to_string_lossy().to_string(),
        output: format!("Created {}/lux.toml with luaide lux new\n", path.display()),
    })))
}

pub fn router() -> axum::Router<Arc<AppState>> {
    axum::Router::new()
        .route("/projects/lux", get(lux_info))
        .route("/projects/create", post(create_project))
}
