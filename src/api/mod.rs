use std::sync::Arc;

use axum::{Json, Router, routing::get};
use serde_json::json;

use crate::state::AppState;

pub mod fs;
pub mod settings;
pub mod projects;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(fs::router())
        .merge(settings::router())
        .merge(crate::debug::router())
        .merge(crate::intel::router())
        .merge(crate::vcs::router())
        .merge(projects::router())
        .route("/health", get(health))
        .route("/info", get(info))
        .route("/libraries", get(crate::libraries::libraries))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({"ok": true, "version": env!("CARGO_PKG_VERSION")}))
}

async fn info() -> Json<serde_json::Value> {
    Json(json!({
        "name": "rustluaide",
        "version": env!("CARGO_PKG_VERSION"),
        "engine": crate::run::engine_name(),
        "features": {
            "lua54": cfg!(feature = "lua54"),
            "luajit": cfg!(feature = "luajit"),
        }
    }))
}
