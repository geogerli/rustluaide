use std::path::PathBuf;

use mlua::Lua;

/// Lua code that makes native libraries discoverable in configured/current
/// directories. `__luaide_lib_dirs` (a Lua table of absolute paths) is injected
/// by `configure`; the same logic lives in assets/agent.lua for external
/// interpreters, reading `LUAIDE_LIB_DIRS` instead.
pub const LIB_PATHS_LUA: &str = r#"
local ffi = (package.loaded and package.loaded["ffi"])
if not ffi and package.preload and package.preload["ffi"] then
  local ok, lib = pcall(package.preload["ffi"])
  if ok then
    ffi = lib
    package.loaded["ffi"] = lib
  end
end
local dirs = __luaide_lib_dirs or {}
__luaide_lib_dirs = nil
for i = #dirs, 1, -1 do
  package.cpath = dirs[i] .. "/?.so;" .. package.cpath
end
if ffi and ffi.load and not ffi.luaide_lib_paths_ready then
  ffi.luaide_lib_paths_ready = true
  local raw_load = ffi.load
  local function exists(path)
    local f = io.open(path, "rb")
    if f then f:close(); return true end
    return false
  end
  ffi.load = function(name, ...)
    if type(name) == "string" and not name:find("/") and #dirs > 0 then
      local candidates = { name, "lib" .. name .. ".so", name .. ".so",
                           "lib" .. name, name .. ".dylib" }
      for _, dir in ipairs(dirs) do
        for _, cand in ipairs(candidates) do
          local path = dir .. "/" .. cand
          if exists(path) then return raw_load(path, ...) end
        end
      end
    end
    return raw_load(name, ...)
  end
end
"#;

/// Install the FFI guard and native library lookup paths into an embedded VM.
pub fn configure(lua: &Lua, dirs: &[PathBuf]) {
    crate::util::guard_ffi(lua);
    let Ok(table) = lua.create_table() else { return };
    for (index, dir) in dirs.iter().enumerate() {
        if table.set(index + 1, dir.to_string_lossy().to_string()).is_err() {
            return;
        }
    }
    if lua.globals().set("__luaide_lib_dirs", table).is_err() {
        return;
    }
    let _ = lua.load(LIB_PATHS_LUA).set_name("=luaide-lib-paths").exec();
}

/// Colon-separated value for `LUAIDE_LIB_DIRS` (used by the debug agent).
pub fn env_value(dirs: &[PathBuf]) -> String {
    dirs.iter()
        .map(|dir| dir.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(":")
}

/// `LD_LIBRARY_PATH` for child interpreters, preserving the existing value.
pub fn ld_library_path(dirs: &[PathBuf]) -> String {
    let mut parts: Vec<String> = dirs
        .iter()
        .map(|dir| dir.to_string_lossy().to_string())
        .collect();
    if let Some(existing) = std::env::var_os("LD_LIBRARY_PATH") {
        parts.push(existing.to_string_lossy().to_string());
    }
    parts.join(":")
}
