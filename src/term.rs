use std::{
    io::{Read, Write},
    sync::Arc,
};

use axum::{
    extract::{
        Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct TermQuery {
    #[serde(default)]
    pub cwd: Option<String>,
}

/// One PTY per websocket. Output is pushed as binary frames; input and resize
/// are JSON text frames: {"type":"input","data":"..."} / {"type":"resize",...}
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(query): Query<TermQuery>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state, query.cwd))
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>, cwd: Option<String>) {
    let workspace = state.workspace();
    let cwd = cwd
        .and_then(|c| crate::util::resolve_in_workspace(&workspace, &c).ok())
        .filter(|p| p.is_dir())
        .unwrap_or(workspace);

    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(PtySize {
        rows: 24,
        cols: 80,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(pair) => pair,
        Err(err) => {
            let _ = socket
                .send(Message::Text(
                    json!({"type":"error","message":format!("cannot open pty: {err}")})
                        .to_string()
                        .into(),
                ))
                .await;
            return;
        }
    };

    let mut command = CommandBuilder::new(state.config.shell.clone());
    command.cwd(cwd.clone());
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let mut child = match pair.slave.spawn_command(command) {
        Ok(child) => child,
        Err(err) => {
            let _ = socket
                .send(Message::Text(
                    json!({"type":"error","message":format!("cannot start shell: {err}")})
                        .to_string()
                        .into(),
                ))
                .await;
            return;
        }
    };
    drop(pair.slave);

    let master = Arc::new(parking_lot::Mutex::new(pair.master));
    let reader = match master.lock().try_clone_reader() {
        Ok(reader) => reader,
        Err(err) => {
            warn!("pty reader failed: {err}");
            let _ = child.kill();
            return;
        }
    };
    let writer = match master.lock().take_writer() {
        Ok(writer) => writer,
        Err(err) => {
            warn!("pty writer failed: {err}");
            let _ = child.kill();
            return;
        }
    };
    let writer = Arc::new(parking_lot::Mutex::new(writer));

    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(128);
    let reader_thread = std::thread::spawn(move || {
        let mut reader = reader;
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    if tx.blocking_send(buffer[..n].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    info!(?cwd, "terminal session started");

    loop {
        tokio::select! {
            chunk = rx.recv() => {
                match chunk {
                    Some(chunk) => {
                        if socket.send(Message::Binary(chunk.into())).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(text.as_str()) {
                            match value.get("type").and_then(|t| t.as_str()) {
                                Some("input") => {
                                    if let Some(data) = value.get("data").and_then(|d| d.as_str()) {
                                        let mut writer = writer.lock();
                                        let _ = writer.write_all(data.as_bytes());
                                        let _ = writer.flush();
                                    }
                                }
                                Some("resize") => {
                                    let cols = value.get("cols").and_then(|v| v.as_u64()).unwrap_or(80) as u16;
                                    let rows = value.get("rows").and_then(|v| v.as_u64()).unwrap_or(24) as u16;
                                    let _ = master.lock().resize(PtySize {
                                        rows: rows.max(2),
                                        cols: cols.max(2),
                                        pixel_width: 0,
                                        pixel_height: 0,
                                    });
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Binary(_))) => {}
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    let _ = child.kill();
    drop(writer);
    let _ = reader_thread.join();
}
