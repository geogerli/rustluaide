use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{
    Json,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpListener,
    process::{Child, Command},
    sync::{broadcast, mpsc, Mutex},
    time::timeout,
};
use tracing::{info, warn};

use crate::{
    error::{ApiError, ApiResult},
    state::AppState,
    util::{now_ms, resolve_in_workspace},
};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BreakpointFile {
    pub path: String,
    #[serde(default)]
    pub lines: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DebugStatus {
    pub state: String,
    pub session_id: Option<String>,
    pub interpreter: Option<String>,
    pub script: Option<String>,
    pub mode: Option<String>,
    pub error: Option<String>,
    pub started_at: Option<i64>,
}

impl DebugStatus {
    fn idle() -> Self {
        Self {
            state: "idle".into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    pub script: String,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub interpreter: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub stop_on_entry: Option<bool>,
}

struct Session {
    id: String,
    child: Child,
    commands: mpsc::Sender<String>,
    reader: tokio::task::JoinHandle<()>,
    writer: tokio::task::JoinHandle<()>,
}

/// Owns the single active debug session, the agent event bus and the status.
pub struct DebugManager {
    session: Mutex<Option<Session>>,
    status: parking_lot::RwLock<DebugStatus>,
    events: broadcast::Sender<String>,
}

impl DebugManager {
    pub fn new() -> Self {
        let (events, _) = broadcast::channel(2048);
        Self {
            session: Mutex::new(None),
            status: parking_lot::RwLock::new(DebugStatus::idle()),
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<String> {
        self.events.subscribe()
    }

    pub fn status(&self) -> DebugStatus {
        self.status.read().clone()
    }

    fn set_status(&self, status: DebugStatus) {
        *self.status.write() = status.clone();
        self.broadcast(json!({
            "event": "status",
            "state": status.state,
            "sessionId": status.session_id,
            "interpreter": status.interpreter,
            "script": status.script,
            "mode": status.mode,
            "error": status.error,
        }));
    }

    pub fn broadcast(&self, value: Value) {
        let _ = self.events.send(value.to_string());
    }

    pub async fn stop(&self) -> ApiResult<DebugStatus> {
        let session = self.session.lock().await.take();
        if let Some(mut session) = session {
            let _ = session.commands.try_send(
                json!({"id": 0, "cmd": "stop"}).to_string(),
            );
            tokio::time::sleep(Duration::from_millis(80)).await;
            let _ = session.child.kill().await;
            session.reader.abort();
            session.writer.abort();
            self.broadcast(json!({"event": "terminated", "code": 0, "reason": "stopped"}));
        }
        let status = DebugStatus::idle();
        self.set_status(status.clone());
        Ok(status)
    }

    pub async fn start(
        self: &Arc<Self>,
        state: &Arc<AppState>,
        req: StartRequest,
    ) -> ApiResult<DebugStatus> {
        self.stop().await.ok();

        let workspace = state.workspace();
        let script = resolve_in_workspace(&workspace, &req.script)?;
        if !script.is_file() {
            return Err(ApiError::not_found(format!(
                "script not found: {}",
                req.script
            )));
        }

        let mode = req.mode.clone().unwrap_or_else(|| "lua".into());
        let interpreter = req
            .interpreter
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| match mode.as_str() {
                "luajit" => state
                    .get_string("settings.interpreterLuajit")
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| Some(state.config.luajit_bin.clone())),
                _ => state
                    .get_string("settings.interpreterLua")
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| Some(state.config.lua_bin.clone())),
            })
            .unwrap_or_else(|| "builtin".into());

        let agent = state.config.agent_path();
        if !agent.is_file() {
            write_agent(&state.config.data_dir)?;
        }
        let (program, prefix_args, interpreter, note) =
            resolve_interpreter(&interpreter, &agent);
        if let Some(note) = &note {
            warn!("{note}");
            self.broadcast(json!({
                "event": "output",
                "stream": "stderr",
                "text": format!("{note}\n"),
            }));
        }

        let cwd = script.parent().unwrap_or(&workspace).to_path_buf();
        let lib_dirs = state.config.library_dirs(&workspace, &[cwd.clone()]);

        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| ApiError::internal(format!("cannot open debug port: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| ApiError::internal(e.to_string()))?
            .port();

        let mut command = Command::new(&program);
        command
            .args(&prefix_args)
            .arg(&script)
            .args(&req.args)
            .current_dir(&cwd)
            .env("LUAIDE_HOST", "127.0.0.1")
            .env("LUAIDE_PORT", port.to_string())
            .env("LUAIDE_COUNT", state.config.count_hook.to_string())
            .env("LUAIDE_LIB_DIRS", crate::lua_paths::env_value(&lib_dirs))
            .env("LD_LIBRARY_PATH", crate::lua_paths::ld_library_path(&lib_dirs))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);

        info!(?interpreter, ?script, port, "starting debug session");
        let mut child = command.spawn().map_err(|e| {
            ApiError::bad_request(format!("cannot start interpreter '{interpreter}': {e}"))
        })?;

        let child_stdout = child.stdout.take();
        let child_stderr = child.stderr.take();
        let child_stdin = child.stdin.take();
        if let Some(stderr) = child_stderr {
            let events = self.events.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = events.send(
                        json!({"event":"output","stream":"stderr","text": format!("{line}\n")})
                            .to_string(),
                    );
                }
            });
        }
        let Some(child_stdout) = child_stdout else {
            let _ = child.kill().await;
            return Err(ApiError::internal("cannot capture interpreter stdout"));
        };

        // The agent normally connects back over TCP (LuaSocket or LuaJIT FFI).
        // Plain Lua without LuaSocket falls back to a JSON protocol on
        // stdin/stdout, which we detect by racing the listener against the child
        // writing its `ready` event.
        enum Choice {
            Socket(tokio::net::TcpStream),
            Stdio,
        }
        let mut stdout_reader = BufReader::new(child_stdout);
        let mut first_line = String::new();
        let choice = timeout(Duration::from_secs(20), async {
            tokio::select! {
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => Some(Choice::Socket(stream)),
                    Err(err) => {
                        warn!("debug listener accept failed: {err}");
                        None
                    }
                },
                read = stdout_reader.read_line(&mut first_line) => match read {
                    Ok(n) if n > 0 => Some(Choice::Stdio),
                    _ => None,
                },
            }
        })
        .await;

        let choice = match choice {
            Ok(Some(choice)) => choice,
            Ok(None) => {
                let _ = child.kill().await;
                return Err(ApiError::internal(format!(
                    "debug agent failed to start with '{interpreter}' (check that the interpreter exists and can run the agent)"
                )));
            }
            Err(_) => {
                let _ = child.kill().await;
                return Err(ApiError::internal(
                    "debug agent did not connect and produced no output; check the interpreter path and permissions",
                ));
            }
        };

        let session_id = uuid::Uuid::new_v4().to_string();
        let (commands, mut command_rx) = mpsc::channel::<String>(256);
        let mut stdio_mode = false;
        let mut initial_line: Option<String> = None;

        let (reader_source, writer_sink): (
            Box<dyn AsyncBufRead + Send + Unpin>,
            Box<dyn AsyncWrite + Send + Unpin>,
        ) = match choice {
            Choice::Socket(stream) => {
                let _ = stream.set_nodelay(true);
                let (read_half, write_half) = stream.into_split();
                let events = self.events.clone();
                tokio::spawn(async move {
                    let mut lines = stdout_reader.lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let _ = events.send(
                            json!({"event":"output","stream":"child","text": format!("{line}\n")})
                                .to_string(),
                        );
                    }
                });
                (Box::new(BufReader::new(read_half)), Box::new(write_half))
            }
            Choice::Stdio => {
                stdio_mode = true;
                initial_line = Some(first_line.clone());
                let Some(stdin) = child_stdin else {
                    let _ = child.kill().await;
                    return Err(ApiError::internal("cannot capture interpreter stdin"));
                };
                (Box::new(stdout_reader), Box::new(stdin))
            }
        };

        let writer = tokio::spawn(async move {
            let mut sink = writer_sink;
            while let Some(line) = command_rx.recv().await {
                let mut payload = line.into_bytes();
                payload.push(b'\n');
                if sink.write_all(&payload).await.is_err() {
                    break;
                }
                let _ = sink.flush().await;
            }
        });

        let manager = self.clone();
        let sid = session_id.clone();
        let reader = tokio::spawn(async move {
            if let Some(first) = initial_line {
                let first = first.trim_end().to_string();
                if !first.is_empty() {
                    manager.handle_agent_line(&sid, &first);
                }
            }
            let mut lines = reader_source.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if stdio_mode && !trimmed.starts_with('{') {
                    let _ = manager.events.send(
                        json!({"event":"output","stream":"child","text": format!("{line}\n")})
                            .to_string(),
                    );
                    continue;
                }
                manager.handle_agent_line(&sid, &line);
            }
            manager.handle_agent_closed(&sid).await;
        });

        let status = DebugStatus {
            state: "starting".into(),
            session_id: Some(session_id.clone()),
            interpreter: Some(interpreter.clone()),
            script: Some(script.to_string_lossy().to_string()),
            mode: Some(mode.clone()),
            error: None,
            started_at: Some(now_ms()),
        };
        self.set_status(status.clone());

        let breakpoints = load_breakpoints(state, &workspace);
        let init = json!({
            "id": 1,
            "cmd": "initialize",
            "breakpoints": breakpoints,
            "stopOnEntry": req.stop_on_entry.unwrap_or(false),
        });
        let _ = commands.send(init.to_string()).await;
        let _ = commands.send(json!({"id": 2, "cmd": "run"}).to_string()).await;

        *self.session.lock().await = Some(Session {
            id: session_id,
            child,
            commands,
            reader,
            writer,
        });

        self.broadcast(json!({"event": "session", "sessionId": status.session_id}));
        Ok(status)
    }

    fn handle_agent_line(&self, session_id: &str, line: &str) {
        let parsed: Option<Value> = serde_json::from_str(line).ok();
        if let Some(value) = &parsed {
            match value.get("event").and_then(|e| e.as_str()) {
                Some("stopped") => {
                    let mut status = self.status();
                    if status.session_id.as_deref() == Some(session_id) {
                        status.state = "paused".into();
                        self.set_status(status);
                    }
                }
                Some("terminated") => {
                    let mut status = self.status();
                    if status.session_id.as_deref() == Some(session_id) {
                        status.state = "terminated".into();
                        self.set_status(status);
                    }
                }
                Some("ready") | Some("session") => {
                    let mut status = self.status();
                    if status.session_id.as_deref() == Some(session_id) {
                        status.state = "running".into();
                        self.set_status(status);
                    }
                }
                _ => {}
            }
        }
        let _ = self.events.send(line.to_string());
    }

    async fn handle_agent_closed(&self, session_id: &str) {
        let remove = {
            let guard = self.session.lock().await;
            guard
                .as_ref()
                .map(|s| s.id == session_id)
                .unwrap_or(false)
        };
        if !remove {
            return;
        }
        let status = {
            let mut status = self.status();
            if status.session_id.as_deref() == Some(session_id) {
                if status.state != "terminated" {
                    status.state = "terminated".into();
                }
                self.set_status(status.clone());
            }
            status
        };
        let session = self.session.lock().await.take();
        if let Some(mut session) = session {
            let _ = session.child.kill().await;
            session.writer.abort();
            // Do not abort the reader: it is the current task.
        }
        self.broadcast(json!({
            "event": "terminated",
            "code": 0,
            "reason": "debug process exited",
            "sessionId": status.session_id,
        }));
    }

    pub async fn send_command(&self, message: &str) -> ApiResult<()> {
        let guard = self.session.lock().await;
        let Some(session) = guard.as_ref() else {
            return Err(ApiError::bad_request("no active debug session"));
        };
        session
            .commands
            .send(message.to_string())
            .await
            .map_err(|_| ApiError::internal("debug channel is closed"))
    }
}

/// Locate an interpreter on PATH (or as an explicit path).
fn find_executable(name: &str) -> Option<PathBuf> {
    if name.eq_ignore_ascii_case("builtin") {
        return None;
    }
    let candidate = Path::new(name);
    if candidate.components().count() > 1 {
        return candidate.is_file().then(|| candidate.to_path_buf());
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let full = dir.join(name);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

/// Decide how to launch the debug agent:
/// - `"builtin"` (or a missing interpreter) -> this executable in
///   `--lua-agent` mode, using the embedded mlua VM;
/// - an existing executable -> `lua agent.lua <script>`.
///
/// Returns (program, prefix args, human readable label, optional notice).
fn resolve_interpreter(
    requested: &str,
    agent: &Path,
) -> (String, Vec<String>, String, Option<String>) {
    let builtin = |notice: Option<String>| {
        let program = std::env::current_exe()
            .unwrap_or_else(|_| PathBuf::from("rustluaide"))
            .to_string_lossy()
            .to_string();
        (
            program,
            vec!["--lua-agent".into(), agent.to_string_lossy().to_string()],
            format!("builtin {}", crate::run::engine_name()),
            notice,
        )
    };

    if requested.trim().is_empty() || requested.eq_ignore_ascii_case("builtin") {
        return builtin(None);
    }
    match find_executable(requested) {
        Some(path) => (
            path.to_string_lossy().to_string(),
            vec![agent.to_string_lossy().to_string()],
            requested.to_string(),
            None,
        ),
        None => builtin(Some(format!(
            "interpreter '{requested}' not found; falling back to embedded {} VM",
            crate::run::engine_name()
        ))),
    }
}

fn write_agent(data_dir: &std::path::Path) -> ApiResult<()> {
    std::fs::create_dir_all(data_dir)?;
    let target = data_dir.join("agent.lua");
    std::fs::write(&target, include_str!("../assets/agent.lua"))?;
    Ok(())
}

pub fn install_agent(state: &AppState) -> ApiResult<()> {
    write_agent(&state.config.data_dir)
}

fn breakpoints_key(workspace: &std::path::Path) -> String {
    format!("breakpoints:{}", crate::util::workspace_key(workspace))
}

pub fn load_breakpoints(state: &AppState, workspace: &std::path::Path) -> Vec<Value> {
    let key = breakpoints_key(workspace);
    let files: Vec<BreakpointFile> = state.db.get_json(&key).ok().flatten().unwrap_or_default();
    files
        .into_iter()
        .filter(|f| !f.lines.is_empty())
        .map(|f| {
            let abs = resolve_in_workspace(workspace, &f.path)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| f.path.clone());
            json!({"path": abs, "lines": f.lines})
        })
        .collect()
}

pub async fn get_breakpoints(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<Vec<BreakpointFile>>> {
    let key = breakpoints_key(&state.workspace());
    let files = state.db.get_json(&key)?.unwrap_or_default();
    Ok(Json(files))
}

pub async fn set_breakpoints(
    State(state): State<Arc<AppState>>,
    Json(files): Json<Vec<BreakpointFile>>,
) -> ApiResult<Json<Vec<BreakpointFile>>> {
    let workspace = state.workspace();
    let key = breakpoints_key(&workspace);
    state.db.set_json(&key, &files)?;

    if state.debug.status().state != "idle" {
        let payload = load_breakpoints(&state, &workspace);
        let msg = json!({
            "id": 0,
            "cmd": "setBreakpoints",
            "breakpoints": payload,
        });
        let _ = state.debug.send_command(&msg.to_string()).await;
    }
    Ok(Json(files))
}

pub async fn start(
    State(state): State<Arc<AppState>>,
    Json(req): Json<StartRequest>,
) -> ApiResult<Json<DebugStatus>> {
    let status = state.debug.start(&state, req).await?;
    Ok(Json(status))
}

pub async fn stop(State(state): State<Arc<AppState>>) -> ApiResult<Json<DebugStatus>> {
    Ok(Json(state.debug.stop().await?))
}

pub async fn status(State(state): State<Arc<AppState>>) -> ApiResult<Json<DebugStatus>> {
    Ok(Json(state.debug.status()))
}

pub async fn command(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> ApiResult<Json<Value>> {
    state.debug.send_command(&payload.to_string()).await?;
    Ok(Json(json!({"ok": true})))
}

/// Websocket bridge between the browser and the debug agent. Every JSON line
/// sent by the agent is forwarded verbatim; messages from the browser are
/// forwarded back to the agent.
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    let status = state.debug.status();
    let hello = json!({
        "event": "status",
        "state": status.state,
        "sessionId": status.session_id,
        "interpreter": status.interpreter,
        "script": status.script,
        "mode": status.mode,
        "error": status.error,
    });
    if socket
        .send(Message::Text(hello.to_string().into()))
        .await
        .is_err()
    {
        return;
    }

    let mut rx = state.debug.subscribe();
    loop {
        tokio::select! {
            event = rx.recv() => {
                match event {
                    Ok(line) => {
                        if socket.send(Message::Text(line.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            message = socket.recv() => {
                match message {
                    Some(Ok(Message::Text(text))) => {
                        if let Err(err) = state.debug.send_command(text.as_str()).await {
                            warn!("debug command failed: {err:?}");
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
}

/// Runs a Lua file once with the embedded mlua VM (no breakpoints) and returns
/// captured output. Useful on boards without a `lua` executable.
pub async fn run_script(
    State(state): State<Arc<AppState>>,
    Json(req): Json<RunRequest>,
) -> ApiResult<Json<crate::run::RunResult>> {
    let workspace = state.workspace();
    let script = resolve_in_workspace(&workspace, &req.script)?;
    let script_dir = script.parent().unwrap_or(&workspace).to_path_buf();
    let lib_dirs = state.config.library_dirs(&workspace, &[script_dir]);
    let result =
        tokio::task::spawn_blocking(move || crate::run::run_file(&script, req.args, &lib_dirs))
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(result))
}

#[derive(Debug, Deserialize)]
pub struct RunRequest {
    pub script: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub fn router() -> axum::Router<Arc<AppState>> {
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/debug/start", post(start))
        .route("/debug/stop", post(stop))
        .route("/debug/status", get(status))
        .route("/debug/command", post(command))
        .route("/debug/breakpoints", get(get_breakpoints).put(set_breakpoints))
        .route("/run", post(run_script))
}
