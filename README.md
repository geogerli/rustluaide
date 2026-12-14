# LuaIDE

[English](README.md) | [简体中文](README.zh-CN.md)

A Lua / LuaJIT IDE that runs **directly on ARM target boards**. A single Rust
binary serves a JetBrains-style web IDE, an on-board shell terminal, Lua/LuaJIT
breakpoint debugging, language intelligence and version control. The frontend is
compiled into the executable via `include_dir!`, so no extra files are needed at
runtime.

| Layer | Technology |
| --- | --- |
| Backend | Rust, axum (HTTP + WebSocket), redb (persistence), mlua (embedded Lua VM), portable-pty (terminal) |
| Frontend | React + TypeScript, CodeMirror 6, xterm.js, built with Bun / Vite |
| Debugging | JSON-lines agent injected into the target interpreter (`assets/agent.lua`) |
| Cross-compilation | `cargo zigbuild`, frontend embedded with `include_dir` |

---

## Features

- **Lua and LuaJIT breakpoint debugging**: breakpoints, continue, pause, stepping
  (in / over / out), call stack, locals / upvalues / globals, expandable tables,
  expression evaluation and watches.
- **Multi-thread (coroutine) debugging**: every coroutine is registered as a thread
  with its own debug hook; the sidebar and debugger tool window show thread state
  and the paused thread's stack.
- **No external interpreter required**: the built-in `--lua-agent` mode runs the
  debug agent with the embedded mlua VM; external `lua` / `luajit` can be configured too.
- **Single-file static binary**: the frontend is unconditionally embedded via
  `include_dir!`; `build.rs` generates a placeholder page when the frontend has
  not been built, so `cargo check/build` always works.
- **External Libraries**: a JetBrains-like External Libraries node showing
  Lua / LuaJIT system libraries, Lux dependencies (`.lux` rock tree) and
  workspace / custom third-party libraries. Expandable, read-only, and included in
  completion, go-to-definition and reference search.
- **Built-in Lux project management**: the `luaide lux` subcommand family is
  compiled into the binary (no external `lx` needed); creating a project generates
  a `lux.toml` skeleton and switches the workspace automatically. `.lux`
  dependencies appear under External Libraries.
- **Open Folder**: a directory browser dialog to switch workspaces (project tree,
  VCS, index and breakpoints refresh accordingly).
- **Editor context menu**: Go to Definition, Find References, Toggle Breakpoint,
  Copy / Cut / Paste / Select All, Save.
- **Definition and references**: `F12` goes to definition, `Alt+F7` finds the same
  identifier across the workspace (lexer-based, ignoring comments and strings);
  results are shown in the sidebar.
- **JetBrains-style UI**: activity bar, project tree, tabs and breadcrumbs,
  Structure view, command palette, bottom tool windows, status bar, Darcula theme.
- **On-board shell terminal**: real PTY + xterm.js with window resizing.
- **Version control**: uses git when available; otherwise a content-addressed
  snapshot VCS built on redb, supporting status / log / diff / commit / restore.
- **Language intelligence**: contextual completion (locals, globals, workspace
  symbols, table fields/methods, Lua/LuaJIT builtins, `require` module aliases),
  hover docs, go-to-definition, document symbols and syntax diagnostics.
- **Run**: executes the current file with the embedded mlua VM and shows output.

![LuaIDE — JetBrains-style Lua IDE running on a target board](assets/screenshot.png)

---

## Quick Start

```bash
# Build the frontend and compile (default: aarch64-unknown-linux-musl static single file)
./build.sh

# Current host build
./build.sh --target host
# Embedded LuaJIT (required when scripts use ffi)
./build.sh --lua luajit --target armv7-unknown-linux-musleabihf
# or TARGET=host ./build.sh

# Show build script help and supported targets
./build.sh --help

# Run (host build example)
./target/release/luaide-static/luaide --help
./target/release/luaide-static/luaide --addr 0.0.0.0:7070 --workspace /path/to/project
```

Open `http://<board-ip>:7070` in a browser. For development you can also:

```bash
cd frontend && bun install && bun run dev   # Vite dev server
cargo run                                   # backend (frontend is embedded)
```

Prerequisites: `rustup`, stable Rust, `bun`, `zig` (cross-compilation),
`cargo-zigbuild` (`cargo install cargo-zigbuild`). Install cross targets with
`rustup target add <target>`.

### Build Artifacts

`build.sh` produces `target/<target>/release/luaide-static/`:

```
luaide        # single executable (frontend included)
luaide.toml   # optional external config overriding compiled-in defaults
run.sh        # convenience launcher
```

`luaide` can be **copied anywhere and run on its own**; a sibling `luaide.toml` is
an optional override.

---

## Command Line Options

```
rustluaide [options]
rustluaide lux <command> [options]   built-in Lux project management (new/add/remove/info/tree/run/help)

  -c, --config <file>        TOML config file path
  -a, --addr <address>       listen address, default 0.0.0.0:7070
  -w, --workspace <dir>      workspace directory
  -d, --data-dir <dir>       data directory (redb database and agent.lua)
      --lua <interpreter>    Lua interpreter: builtin or executable path
      --luajit <interpreter> LuaJIT interpreter: builtin or executable path
      --shell <program>      shell used by the terminal
      --debug-engine <name>  default debug engine: lua | luajit
      --vcs <backend>        version control: auto | git | builtin
      --library-path <dir>   add a native library search directory (repeatable)
  -V, --version              show version
  -h, --help                 show help
```

`--lua-agent <agent.lua> <script.lua> [args…]` is an internal reserved mode that
lets the debugger use this binary as a Lua interpreter; you never call it manually.

---

## Configuration

The config file is the root `luaide.toml` (also compiled into the binary as defaults):

```toml
[server]
addr = "0.0.0.0:7070"
data_dir = ""          # empty = platform data dir / rustluaide

[workspace]
path = ""              # empty = current directory

[interpreters]
# "builtin" runs the debug agent with the VM embedded in the binary;
# an absolute path or a name on PATH also works
lua = "builtin"
luajit = "builtin"

[paths]
library = []           # extra native library directories; relative to the workspace,
                       # current directories are always included automatically

[terminal]
shell = ""             # empty = $SHELL

[debug]
mode = "luajit"        # default debug engine: luajit | lua
stop_on_entry = false
count_hook = 50000     # instruction interval for pause checks

[vcs]
backend = "auto"       # auto | git | builtin

[ui]
theme = "dark"
font_size = 14
tab_size = 4
```

**External config lookup order**: `--config` → `LUAIDE_CONFIG` → `./luaide.toml` →
the executable's directory → `~/.config/rustluaide/luaide.toml`. An external file
only needs the fields it overrides (merged with the built-in defaults).

**Precedence** (low → high): built-in `luaide.toml` < external TOML < environment
variables < command-line options < values saved from the IDE Settings dialog (redb).

Environment variables: `LUAIDE_CONFIG`, `LUAIDE_ADDR`, `LUAIDE_WORKSPACE`,
`LUAIDE_DATA`, `LUAIDE_LUA`, `LUAIDE_LUAJIT`, `LUAIDE_SHELL`,
`LUAIDE_VCS_BACKEND`, `LUAIDE_COUNT`, `LUAIDE_LIBRARY_PATHS` (extra external
library **source** directories), `LUAIDE_NATIVE_LIB_PATHS` (extra native library
directories, `:` separated, equivalent to `[paths].library`).
`GET /api/config` shows the effective configuration; Settings (Ctrl+,) displays
the current config file path.

---

## Debugging

Select a Lua file and press `F5`. The backend writes `assets/agent.lua` to the data
directory and launches the agent with the chosen interpreter; the agent speaks
JSON-lines over `/ws/debug`, while the backend uses `debug.sethook` line hooks plus
count hooks for breakpoints, stepping and pausing.

### Interpreters and Transports

| Case | Transport | Notes |
| --- | --- | --- |
| `builtin` (embedded mlua VM, LuaJIT build) | LuaJIT FFI / TCP | zero external dependencies, pause-while-running supported |
| `builtin` (embedded mlua VM, Lua 5.4 build) | stdin/stdout | breakpoints, stepping, stack, variables and coroutines all work; **pause-while-running unavailable** |
| External LuaJIT, or Lua with LuaSocket | TCP | full functionality |
| Plain Lua (no socket/FFI) | stdin/stdout fallback | same as above, no pause-while-running |

`resolve_interpreter` probes PATH / absolute paths; if an interpreter is missing it
falls back to the embedded VM and explains this in the debug console, instead of
failing with `No such file or directory`.

### Threads (Coroutines)

Coroutines in LuaJIT / Lua 5.4 (`coroutine.create`, `coroutine.wrap`,
`lua_newthread`) appear as threads in the sidebar and debugger tool window, each
with its own hook, so hitting a breakpoint inside a coroutine shows the correct
thread, stack and locals. Native OS threads own separate `lua_State` objects and
would need the agent loaded into each state; that is not covered yet.

### Breakpoints

Breakpoints are stored per workspace in redb and shown in the editor gutter and
debug sidebar; changes made during a session are pushed to the agent immediately.

---

## Open Folder, Context Menu, Definition and References

- **Open Folder**: `Ctrl+Shift+O`, the File menu "Open Folder…", a welcome-page card,
  or the command palette. The dialog browses directories, supports double-click to
  enter and direct absolute path input. The project tree itself also has a context
  menu (new file/folder, rename, delete).
- **Editor context menu**: Go to Definition, Find References, Toggle Breakpoint,
  Copy / Cut / Paste / Select All, Save.
- **Right-click anywhere**: right-clicking blank space in the project file area
  offers New File / New Folder / New Project / Open Folder / Refresh; right-clicking
  a file or folder additionally offers Rename / Delete.
- **Find References**: `Alt+F7`, the context menu or the command palette calls
  `POST /api/intel/references`; results are grouped by file in the "Find References"
  sidebar and clickable.
- **Go to Definition**: `F12` calls `POST /api/intel/definition`, including
  `require` module alias resolution.

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+P` / `Ctrl+Shift+P` | Quick open file / command palette |
| `Ctrl+Shift+O` | Open folder |
| `Ctrl+Shift+N` | New Lux project |
| `Ctrl+S` | Save |
| `Ctrl+B` | Toggle sidebar |
| ``Ctrl+` `` | Toggle terminal |
| `Ctrl+,` | Settings |
| `Ctrl+W` / `Ctrl+Tab` | Close tab / next tab |
| `Ctrl+Shift+E/F/G/D` | Project / Search / Version Control / Debug |
| `F5` | Debug (continue when paused) |
| `Shift+F5` | Stop debugging |
| `Ctrl+F5` | Run with the embedded VM |
| `F9` | Toggle breakpoint |
| `F10` / `F11` / `Shift+F11` | Step over / into / out |
| `F12` | Go to definition |
| `Alt+F7` | Find references |

---

## External Libraries

The "External Libraries" node at the bottom of the project tree groups Lua sources
outside the workspace:

| Source | Description |
| --- | --- |
| Lua / LuaJIT system libraries | Interpreter `package.path`, `LUA_PATH`/`LUA_CPATH` template directories, and common paths like `/usr/{local/,}share/lua/5.x`, `/usr/{local/,}share/luajit-2.1` |
| Lux dependencies | `.lux/<lua-version>/<hash-name@version>/src` in the workspace, one group per rock |
| Custom / third-party libraries | Workspace `lua_modules/`, `vendor/`, `deps/`, `rocks/`, plus directories from `LUAIDE_LIBRARY_PATHS` |

- Each file has a virtual path `ext://<group-id>/<relative-path>` and opens
  **read-only** (`Ctrl+S` reports read-only and `PUT /api/file` rejects writes).
- These files join the symbol index: completion, `require("…")` module names,
  hover, `F12` go-to-definition and `Alt+F7` references all reach them; the
  `ext://…` paths in results are served by `GET /api/libraries` /
  `GET /api/file?path=ext://…`.
- Up to 500 `.lua`/`.luau` files per group and 1200 external files in the index,
  to keep small boards responsive.

## Built-in Lux Project Management

Lux capabilities are compiled into the binary as the `luaide lux` subcommands —
**no external `lx` to install or call**:

```bash
luaide lux help
luaide lux new my-project --name my-project --description "A sample" --license MIT \
  --maintainer local --labels "cli,learning" --lua-versions ">=5.1" --main src
luaide lux add luassert ">=1.0"        # writes [dependencies] (-b/-t for build/test deps)
luaide lux remove luassert
luaide lux info                        # package/version/lua and dependency counts
luaide lux tree                        # list installed rocks in .lux
luaide lux run [args...]               # run the [run].args entry with the embedded Lua VM
```

`new` generates `lux.toml` (`package`/`version`/`lua`, `[description]`, `[build]`,
`[dependencies]`, `[run]`) plus `src/main.lua` (or `lua/main.lua`). Dependency
declarations, project info and `.lux` tree inspection are built in; `run` uses the
embedded mlua VM with `package.path` configured — no external interpreter needed.

New Project in the web IDE (File menu / welcome page / command palette /
`Ctrl+Shift+N` / blank-area context menu) calls the same built-in implementation
(`POST /api/projects/create`), switches the workspace and refreshes External
Libraries. `GET /api/projects/lux` reports the built-in version and whether the
current workspace is a Lux project.

### Native Library (ffi.load / C module) Paths

LuaJIT's `ffi.load("foo.so")` without a path goes through the system dynamic linker
(which does not search the current directory), while `require` of a C module uses
`package.cpath`. LuaIDE handles both uniformly:

- **Current paths are always included**: workspace, script directory, process cwd.
- **Config file**: `[paths].library = ["lib", "/opt/board/lib"]` (relative to workspace).
- **Environment**: `LUAIDE_NATIVE_LIB_PATHS=/opt/board/lib:./lib`.
- **Command line**: `--library-path /opt/board/lib` (repeatable).

These directories are ① appended to the child process `LD_LIBRARY_PATH` (external
LuaJIT / debug agent); ② prepended to `package.cpath`; ③ used to wrap `ffi.load`
so unqualified names are looked up as `name` / `lib<name>.so` / `<name>.so` etc.
`GET /api/config`'s `libraryPaths` shows the effective configured values.

### `require("ffi")` Recursion / C stack overflow

Symptom (common when an `ffi.lua` declaration stub for a language server sits on
`package.path`):

```
/home/root/LuaJIT/arm32/ffi.lua:1: in main chunk
[C]: in function 'require'
...
C stack overflow
```

Cause: `ffi` is LuaJIT's built-in C library, normally provided by
`package.preload["ffi"]`; if a same-named `ffi.lua` is found first and its first
line calls `require("ffi")`, it recursively requires itself.

LuaIDE protections:

- The debug agent, `luaide lux run` and Ctrl+F5 Run resolve ffi via
  `package.loaded["ffi"]` / `package.preload["ffi"]` instead of file lookup; when
  the VM has no built-in ffi, a preload stub gives a clear error rather than
  recursing.
- External Libraries scanning skips declaration stubs that just require themselves.
- `ffi` is only available with LuaJIT: build with `./build.sh --lua luajit` or
  configure an external LuaJIT in `luaide.toml` / `--luajit`.

Recommendations:

- **Do not load declaration stubs at runtime.** Renaming (e.g. to `ffi_d.lua`) is
  not enough: as long as the main script `require("ffi_d")` / `dofile`s it, the
  first-line `require("ffi")` still executes. Declaration files should contain only
  annotations for completion.
- For `ffi`, build with `./build.sh --lua luajit --target <arm target>`, or set an
  external LuaJIT via `[interpreters].luajit` / `--luajit`. GUI Run,
  `luaide lux run` and the built-in debug agent all load the FFI standard library
  under the luajit engine.
- LuaJIT's `_VERSION` is `Lua 5.1`, so "this VM embeds Lua 5.1" **does not mean the
  LuaJIT engine is missing**; only "ffi requires LuaJIT; rebuild with
  ./build.sh --lua luajit" indicates the lua54 engine.
- Under the default lua54 engine, `require("ffi")` gives a clear error instead of
  recursing.

## Version Control

- **git backend**: uses `git status`, `git log`, `git diff`, `git add/commit`,
  `git show`.
- **Built-in VCS** (when git is absent, or `[vcs].backend` / `--vcs` /
  `LUAIDE_VCS_BACKEND` is `builtin`): each commit stores a `path → sha256` tree and
  content-addressed blobs in redb; status compares the working tree with HEAD,
  diff produces unified diffs, and restore recovers a file or an entire commit.
  Deliberately simple (no branches/merges), suited to firmware scripts where git
  is inconvenient.

Both backends share the same UI: change list, commit message, history, diff viewer,
and restore by file or by commit.

---

## Language Intelligence

- Completion: locals/parameters, globals, workspace symbols, table fields and
  methods, Lua/LuaJIT builtins, `require("…")` module names, and members of
  `local X = require("lib.mod")` aliases.
- Hover: builtin signatures, workspace symbol details.
- Go to definition / document symbols (Structure view) / workspace reference search.
- Diagnostics: compiles the buffer with the embedded mlua VM to report syntax
  errors (Problems panel and status bar count).

The index is a lightweight lexical + symbol-extraction heuristic, not a full type
checker — it prioritizes low latency on small boards.

---

## ARM Cross-Compilation

`build.sh` follows the recommended `cargo zigbuild` usage: it does not override
`CC_*` by hand; cargo-zigbuild supplies the `zig cc` / `zig ar` wrappers (this is
what makes vendored Lua/LuaJIT C sources cross-compile correctly).

```bash
./build.sh                                        # default aarch64-unknown-linux-musl
./build.sh --lua luajit --target armv7-unknown-linux-musleabihf  # embedded LuaJIT with ffi
./build.sh --target aarch64-unknown-linux-gnu
./build.sh --target host                          # current host
```

**`-t/--target` selects the cross target only; the Lua engine is chosen with
`-l/--lua` (or `LUA_ENGINE`)**. A mistaken `./build.sh -t luajit` is recognized as
`-l luajit` with a hint.

`luajit` passes `--no-default-features --features luajit` to compile vendored
LuaJIT into the binary, enabling `ffi` in Run / `luaide lux run` / the built-in
debug agent. For ARM cross builds (ARMv7/ARM64 musl) the script skips linking
LuaJIT's own `luajit` CLI (only `libluajit.a` is needed), avoiding
libunwind/compiler-rt symbol errors; the static artifacts are verified.

Steps: ① `cd frontend && bun install && bun run build`; ② `cargo zigbuild --release
--target <target> [engine args]`; ③ verify the frontend is embedded and musl
targets are statically linked, then produce `luaide-static/`.

Deploy to a board:

```bash
scp -r target/aarch64-unknown-linux-musl/release/luaide-static board:/opt/luaide
ssh board 'cd /opt/luaide && ./run.sh'
```

`deploy/luaide.service` is a sample systemd unit (run it under a dedicated account).

The `mlua` feature decides the **embedded VM** (Run, diagnostics, built-in debug
agent):

```bash
cargo build --no-default-features --features luajit   # embed LuaJIT
cargo build                                          # embed Lua 5.4 (default)
```

---

## HTTP / WebSocket API

| Endpoint | Purpose |
| --- | --- |
| `/api/health`, `/api/info` | Health check and version info |
| `/api/settings`, `/api/config`, `/api/workspaces/open` | Settings, effective config, switch workspace |
| `/api/tree`, `/api/file`, `/api/fs/*`, `/api/files`, `/api/search` | Files and directories |
| `/api/run` | Execute with the embedded VM |
| `/api/debug/start`, `/stop`, `/status`, `/command`, `/breakpoints` | Debug session |
| `/ws/debug`, `/ws/term` | Debug events/commands, PTY terminal |
| `/api/intel/complete`, `/hover`, `/definition`, `/symbols`, `/diagnostics`, `/references` | Language intelligence |
| `/api/libraries` | External library groups and `ext://` virtual paths |
| `/api/projects/lux`, `/api/projects/create` | Built-in Lux info, create project |
| `/api/vcs/info`, `/status`, `/log`, `/diff`, `/commit`, `/restore` | Version control |

All paths outside `/api/*` and `/ws/*` are handled by the embedded frontend (SPA
fallback to `index.html`).

---

## Project Layout

```
.
├── assets/
│   ├── agent.lua             # debug agent injected into lua/luajit (compiled into binary)
│   └── screenshot.png        # UI screenshot
├── build.rs                  # checks / generates frontend/dist placeholder page
├── build.sh                  # single entry point: frontend build + cross compile + packaging
├── Cargo.toml
├── luaide.toml               # default config (also compiled into binary)
├── deploy/luaide.service     # sample systemd unit
├── examples/demo/            # coroutine scheduler demo project
├── frontend/                 # React + TypeScript + CodeMirror + xterm.js
│   ├── dist/                 # build output, embedded by include_dir!
│   └── src/components/NewProjectDialog.tsx  # Lux new-project dialog
└── src/                      # Rust backend
    ├── agent_runner.rs       # built-in interpreter mode (--lua-agent)
    ├── embedded.rs           # include_dir! frontend serving
    ├── debug.rs              # debug session and agent protocol
    ├── intel.rs              # lexer, symbol index, completion/definition/references/diagnostics
    ├── libraries.rs          # system/Lux/third-party library discovery and ext:// read-only files
    ├── lua_paths.rs          # native library lookup for embedded VMs
    ├── lux.rs                # built-in lux subcommands (new/add/remove/info/tree/run)
    ├── vcs.rs                # git / built-in snapshot VCS
    ├── config.rs             # TOML + env + CLI layered configuration
    └── ...
```

---

## License

MIT — see [LICENSE](LICENSE).
