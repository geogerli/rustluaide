mod agent_runner;
mod api;
mod config;
mod db;
mod debug;
mod embedded;
mod error;
mod intel;
mod libraries;
mod lua_paths;
mod lux;
mod run;
mod state;
mod term;
mod util;
mod vcs;

use axum::{Router, routing::get};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::{config::CliOverrides, config::Config, db::Db, state::AppState};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        "{}",
        format!(r#"rustluaide {VERSION}
在 ARM 目标板上运行的 Lua / LuaJIT IDE（单文件静态二进制，前端已内嵌）

用法:
  rustluaide [选项]
  rustluaide lux <命令> [选项]   内置 Lux 项目管理（new/add/remove/info/tree/run/help）

参数:
  -c, --config <文件>        TOML 配置文件路径
  -a, --addr <地址>          监听地址，默认 0.0.0.0:7070
  -w, --workspace <目录>     工作区目录
  -d, --data-dir <目录>      数据目录（redb 数据库与 agent.lua）
      --lua <解释器>         Lua 解释器：builtin 或可执行文件
      --luajit <解释器>      LuaJIT 解释器：builtin 或可执行文件
      --shell <程序>         终端使用的 shell
      --debug-engine <引擎>  默认调试引擎：lua | luajit
      --vcs <后端>           版本管理：auto | git | builtin
  -V, --version              显示版本
  -h, --help                 显示帮助

环境变量（优先级低于命令行）:
  LUAIDE_CONFIG / LUAIDE_ADDR / LUAIDE_WORKSPACE / LUAIDE_DATA /
  LUAIDE_LUA / LUAIDE_LUAJIT / LUAIDE_SHELL / LUAIDE_VCS_BACKEND / LUAIDE_COUNT

配置优先级: 内置 luaide.toml < 外部 TOML < 环境变量 < 命令行 < IDE 设置

脚本使用 ffi 时需要 LuaJIT：用 ./build.sh --lua luajit 构建，或用 --luajit 指定外部 LuaJIT。"#),
    );
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> anyhow::Result<String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("{flag} 需要一个参数，使用 --help 查看用法"))
}

fn parse_cli(args: &[String]) -> anyhow::Result<CliOverrides> {
    let mut cli = CliOverrides::default();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        match flag.as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("rustluaide {VERSION}");
                std::process::exit(0);
            }
            "-c" | "--config" => cli.config = Some(take_value(args, &mut i, &flag)?.into()),
            "-a" | "--addr" => cli.addr = Some(take_value(args, &mut i, &flag)?),
            "-w" | "--workspace" => cli.workspace = Some(take_value(args, &mut i, &flag)?),
            "-d" | "--data-dir" => cli.data_dir = Some(take_value(args, &mut i, &flag)?),
            "--lua" => cli.lua = Some(take_value(args, &mut i, &flag)?),
            "--luajit" => cli.luajit = Some(take_value(args, &mut i, &flag)?),
            "--shell" => cli.shell = Some(take_value(args, &mut i, &flag)?),
            "--debug-engine" => cli.debug_engine = Some(take_value(args, &mut i, &flag)?),
            "--vcs" => cli.vcs = Some(take_value(args, &mut i, &flag)?),
            "--library-path" => cli.library_paths.push(take_value(args, &mut i, &flag)?),
            other => anyhow::bail!("未知参数: {other}\n使用 --help 查看帮助"),
        }
        i += 1;
    }
    Ok(cli)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    // Internal mode: this same executable acts as the Lua interpreter for the
    // debug agent, using the embedded mlua VM (no external lua/luajit needed).
    if args.get(1).map(String::as_str) == Some("--lua-agent") {
        return agent_runner::run(&args[2..]);
    }
    if args.get(1).map(String::as_str) == Some("lux") {
        return lux::run(&args[2..]);
    }
    let cli = parse_cli(&args[1..])?;

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("rustluaide=info,tower_http=warn")),
        )
        .init();

    let config = Config::load(&cli)?;
    vcs::configure_backend(&config.vcs_backend);
    std::fs::create_dir_all(&config.data_dir)?;
    let db = Db::open(&config.db_path())?;
    let state = AppState::new(config.clone(), db)?;
    debug::install_agent(&state).map_err(|e| anyhow::anyhow!("{e:?}"))?;

    // Frontend is always compiled in via include_dir! (see src/embedded.rs).
    let app = Router::new()
        .nest("/api", api::router())
        .route("/ws/term", get(term::ws_handler))
        .route("/ws/debug", get(debug::ws_handler))
        .fallback(embedded::serve)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind(config.addr).await?;
    info!(
        addr = %config.addr,
        workspace = %state.workspace().display(),
        config = %config.config_source(),
        frontend = "embedded",
        vcs = %config.vcs_backend,
        "rustluaide ready"
    );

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
