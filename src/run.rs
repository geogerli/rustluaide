use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};

use mlua::{Lua, MultiValue, Value};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub ok: bool,
    pub output: String,
    pub error: Option<String>,
    pub duration_ms: i64,
    pub engine: String,
}

/// Execute a Lua file in the embedded VM. This is the "run without debugger"
/// path and also works on boards where no `lua` binary is installed.
pub fn run_file(path: &Path, args: Vec<String>, lib_dirs: &[std::path::PathBuf]) -> RunResult {
    let started = Instant::now();
    let code = match std::fs::read_to_string(path) {
        Ok(code) => code,
        Err(err) => {
            return RunResult {
                ok: false,
                output: String::new(),
                error: Some(format!("cannot read {}: {err}", path.display())),
                duration_ms: started.elapsed().as_millis() as i64,
                engine: engine_name(),
            };
        }
    };

    // Load all standard libraries (including LuaJIT's FFI) so `require("ffi")`
    // works in Run just like it does in the debug agent and `lux run`.
    let lua = unsafe { Lua::unsafe_new() };
    crate::lua_paths::configure(&lua, lib_dirs);
    let output = Arc::new(Mutex::new(String::new()));
    let sink = output.clone();

    let print = lua
        .create_function(move |lua, args: MultiValue| {
            let mut buffer = sink.lock().expect("output lock");
            let mut first = true;
            for value in args {
                if !first {
                    buffer.push('\t');
                }
                first = false;
                match value {
                    Value::String(s) => buffer.push_str(&s.to_string_lossy()),
                    Value::Nil => buffer.push_str("nil"),
                    other => {
                        if let Ok(Some(s)) = lua.coerce_string(other) {
                            buffer.push_str(&s.to_string_lossy());
                        }
                    }
                }
            }
            buffer.push('\n');
            Ok(())
        })
        .expect("create print");
    let _ = lua.globals().set("print", print);

    // Make `require` resolve modules relative to the script directory, like
    // running the interpreter with the script's folder as cwd.
    if let Some(dir) = path.parent() {
        if let Ok(package) = lua.globals().get::<mlua::Table>("package") {
            if let Ok(current) = package.get::<String>("path") {
                let dir = dir.to_string_lossy().replace('\\', "/");
                let _ = package.set(
                    "path",
                    format!("{dir}/?.lua;{dir}/?/init.lua;{current}"),
                );
            }
        }
    }

    if let Ok(table) = lua.create_table() {
        let _ = table.set(0, path.to_string_lossy().to_string());
        for (index, arg) in args.iter().enumerate() {
            let _ = table.set(index + 1, arg.clone());
        }
        let _ = lua.globals().set("arg", table);
    }

    let result = lua
        .load(&code)
        .set_name(format!("@{}", path.display()))
        .exec();

    let output = output.lock().map(|s| s.clone()).unwrap_or_default();
    let (ok, error) = match result {
        Ok(()) => (true, None),
        Err(err) => (false, Some(err.to_string())),
    };

    RunResult {
        ok,
        output,
        error,
        duration_ms: started.elapsed().as_millis() as i64,
        engine: engine_name(),
    }
}

pub fn engine_name() -> String {
    if cfg!(feature = "luajit") {
        "luajit (embedded)".to_string()
    } else {
        "lua (embedded)".to_string()
    }
}
