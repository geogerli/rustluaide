mod api;
mod config;
mod db;
mod debug;
mod error;
#[cfg(feature = "embed-frontend")]
mod embedded;
mod intel;
mod run;
mod state;
mod term;
mod util;
mod vcs;

use axum::{Router, routing::get};
#[cfg(not(feature = "embed-frontend"))]
use tower_http::services::{ServeDir, ServeFile};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing::info;
#[cfg(not(feature = "embed-frontend"))]
use tracing::warn;
use tracing_subscriber::EnvFilter;

use crate::{config::Config, db::Db, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("rustluaide=info,tower_http=warn")),
        )
        .init();

    let config = Config::load()?;
    vcs::configure_backend(&config.vcs_backend);
    std::fs::create_dir_all(&config.data_dir)?;
    let db = Db::open(&config.db_path())?;
    let state = AppState::new(config.clone(), db)?;
    debug::install_agent(&state).map_err(|e| anyhow::anyhow!("{e:?}"))?;

    #[cfg(not(feature = "embed-frontend"))]
    let static_dir = config.static_dir.clone();
    #[cfg(not(feature = "embed-frontend"))]
    let index_file = static_dir.join("index.html");

    let app = Router::new()
        .nest("/api", api::router())
        .route("/ws/term", get(term::ws_handler))
        .route("/ws/debug", get(debug::ws_handler));

    #[cfg(feature = "embed-frontend")]
    let app = app.fallback(embedded::serve);

    #[cfg(not(feature = "embed-frontend"))]
    let app = app.fallback_service(
        ServeDir::new(&static_dir).not_found_service(ServeFile::new(&index_file)),
    );

    let app = app
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind(config.addr).await?;
    info!(
        addr = %config.addr,
        workspace = %state.workspace().display(),
        config = %config.config_source(),
        frontend = if config.embed_frontend { "embedded" } else { "disk" },
        vcs = %config.vcs_backend,
        "rustluaide ready"
    );

    #[cfg(not(feature = "embed-frontend"))]
    if !index_file.is_file() {
        warn!(
            "frontend build not found at {} (run: cd frontend && bun install && bun run build)",
            index_file.display()
        );
    }

    let shutdown = async move {
        let _ = tokio::signal::ctrl_c().await;
        info!("shutting down");
        state.debug.stop().await.ok();
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    Ok(())
}
