use anyhow::{Context, Result};

/// Run `assets/agent.lua` with the embedded Lua VM instead of an external
/// `lua` / `luajit` executable. This makes the single static binary able to
/// debug Lua code on boards that have no interpreter installed.
///
/// argv: `--lua-agent <agent.lua> <script.lua> [script args...]`
pub fn run(args: &[String]) -> Result<()> {
    let agent_path = args.first().context("--lua-agent requires agent.lua path")?;
    let source = std::fs::read_to_string(agent_path)
        .with_context(|| format!("reading agent {agent_path}"))?;

    // The debug agent needs the `debug` library (and LuaJIT's `ffi` for the
    // TCP transport), which mlua only loads in its unsafe/new-with-all-libs
    // constructor. This is a dedicated helper process running our own agent.
    let lua = unsafe { mlua::Lua::unsafe_new() };
    let dirs: Vec<std::path::PathBuf> = std::env::var("LUAIDE_LIB_DIRS")
        .unwrap_or_default()
        .split(':')
        .filter(|item| !item.is_empty())
        .map(std::path::PathBuf::from)
        .collect();
    crate::lua_paths::configure(&lua, &dirs);
    let globals = lua.globals();
    let arg = lua
        .create_table()
        .map_err(|err| anyhow::anyhow!("debug agent: {err}"))?;
    arg.set(0, agent_path.as_str())
        .map_err(|err| anyhow::anyhow!("debug agent: {err}"))?;
    for (index, value) in args.iter().skip(1).enumerate() {
        arg.set(index + 1, value.as_str())
            .map_err(|err| anyhow::anyhow!("debug agent: {err}"))?;
    }
    globals
        .set("arg", arg)
        .map_err(|err| anyhow::anyhow!("debug agent: {err}"))?;

    // The agent blocks in its control loop until the script finishes or the
    // session is stopped; os.exit() from Lua terminates this helper process.
    lua.load(&source)
        .set_name(format!("@{agent_path}"))
        .exec()
        .map_err(|err| anyhow::anyhow!("debug agent: {err}"))?;
    Ok(())
}
