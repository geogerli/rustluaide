# LuaIDE

在 **ARM 目标板**上直接运行的 Lua / LuaJIT IDE。一个 Rust 二进制同时提供
JetBrains 风格的 Web IDE、板上的 shell 终端、Lua/LuaJIT 断点调试、语言智能和
版本管理；前端通过 `include_dir!` 编译进二进制，运行时不需要额外文件。

| 层 | 技术 |
| --- | --- |
| 后端 | Rust、axum（HTTP + WebSocket）、redb（持久化）、mlua（嵌入 Lua VM）、portable-pty（终端） |
| 前端 | React + TypeScript、CodeMirror 6、xterm.js，Bun / Vite 构建 |
| 调试 | 注入目标解释器的 JSON-lines agent（`assets/agent.lua`） |
| 交叉编译 | `cargo zigbuild`，`include_dir` 打包前端 |

---

## 主要特性

- **Lua 与 LuaJIT 断点调试**：断点、继续、暂停、单步（in/over/out）、调用栈、
  局部变量/上值/全局、可展开的表、表达式求值与监视。
- **多线程（协程）调试**：每个协程注册为 thread 并安装独立 debug hook，
  侧栏与调试工具窗口显示线程状态与暂停线程的栈。
- **无需外部解释器**：内置 `--lua-agent` 模式用编译进二进制的 mlua VM 运行调试
  agent；也可配置外部 `lua` / `luajit`。
- **单文件静态二进制**：前端由 `include_dir!` 无条件内嵌，`build.rs` 在前端未构建时
  生成占位页，保证 `cargo check/build` 始终可用。
- **External Libraries**：类似 JetBrains 的 External Libraries 节点，展示 Lua / LuaJIT
  系统库、Lux 依赖（`.lux` rock tree）与工作区/自定义的第三方库；可展开、只读打开，
  并参与补全、定义跳转和引用搜索。
- **内置 Lux 项目管理**：`luaide lux` 子命令族直接编译在二进制里（不依赖外部 `lx`），
  新建项目时生成 `lux.toml` 骨架并自动切换工作区；`.lux` 依赖会出现在 External Libraries 中。
- **打开目录**：目录浏览对话框，可切换工作区（项目树、VCS、索引、断点随之刷新）。
- **编辑器右键菜单**：跳转定义、查找引用、切换断点、复制/剪切/粘贴/全选、保存。
- **查找定义与引用**：`F12` 跳转定义，`Alt+F7` 在整个工作区查找同名标识符
  （基于词法分析，忽略注释与字符串），结果在侧栏展示。
- **JetBrains 风格 UI**：活动栏、项目树、标签页与面包屑、结构视图、命令面板、
  底部工具窗口、状态栏、Darcula 配色。
- **板上 shell 终端**：真实 PTY + xterm.js，支持窗口缩放。
- **版本管理**：有 git 用 git；没有 git 时用 redb 实现的内容寻址快照 VCS，
  支持 status / log / diff / commit / restore。
- **语言智能**：上下文补全（局部变量、全局、工作区符号、表字段/方法、Lua/LuaJIT
  内建、`require` 模块别名）、hover 文档、跳转定义、文档符号、语法诊断。
- **Run**：用嵌入式 mlua VM 执行当前文件并显示输出。

---

## 快速开始

```bash
# 构建前端并编译（默认 aarch64-unknown-linux-musl 静态单文件）
./build.sh

# 当前主机版本
./build.sh --target host
# 内置 LuaJIT（脚本里用 ffi 时必须）
./build.sh --lua luajit --target armv7-unknown-linux-musleabihf
# 或 TARGET=host ./build.sh

# 查看构建脚本帮助与目标列表
./build.sh --help

# 运行（ host 构建示例 ）
./target/release/luaide-static/luaide --help
./target/release/luaide-static/luaide --addr 0.0.0.0:7070 --workspace /path/to/project
```

浏览器打开 `http://<板子IP>:7070`。开发时也可以：

```bash
cd frontend && bun install && bun run dev   # Vite 开发服务器
cargo run                                   # 后端（前端已内嵌）
```

依赖：`rustup`、Rust stable、`bun`、`zig`（交叉编译）、`cargo-zigbuild`
（`cargo install cargo-zigbuild`）。交叉编译目标可用 `rustup target add <target>` 安装。

### 构建产物

`build.sh` 完成后在 `target/<target>/release/luaide-static/` 生成：

```
luaide        # 单可执行文件（含前端）
luaide.toml   # 可选外部配置，覆盖二进制内置默认值
run.sh        # 便捷启动脚本
```

`luaide` 可以**单独拷贝**到任意目录运行；同级 `luaide.toml` 是可选的覆盖配置。

---

## 命令行参数

```
rustluaide [选项]
rustluaide lux <命令> [选项]   内置 Lux 项目管理（new/add/remove/info/tree/run/help）

  -c, --config <文件>        TOML 配置文件路径
  -a, --addr <地址>          监听地址，默认 0.0.0.0:7070
  -w, --workspace <目录>     工作区目录
  -d, --data-dir <目录>      数据目录（redb 数据库与 agent.lua）
      --lua <解释器>         Lua 解释器：builtin 或可执行文件
      --luajit <解释器>      LuaJIT 解释器：builtin 或可执行文件
      --shell <程序>         终端使用的 shell
      --debug-engine <引擎>  默认调试引擎：lua | luajit
      --vcs <后端>           版本管理：auto | git | builtin
      --library-path <目录>  追加动态库搜索目录（可重复）
  -V, --version              显示版本
  -h, --help                 显示帮助
```

`--lua-agent <agent.lua> <script.lua> [参数…]` 为内部保留模式，供调试器把本二进制
当作 Lua 解释器使用，不需要手工调用。

---

## 配置

配置文件是根目录的 `luaide.toml`（也编译进二进制作为默认值）：

```toml
[server]
addr = "0.0.0.0:7070"
data_dir = ""          # 空 = 平台数据目录/rustluaide

[workspace]
path = ""              # 空 = 当前目录

[interpreters]
# "builtin" 用二进制内嵌的 Lua VM 运行调试 agent；也可填绝对路径或 PATH 中的名字
lua = "builtin"
luajit = "builtin"

[paths]
library = []           # 动态库额外搜索目录；相对路径基于工作区，当前目录始终自动包含

[terminal]
shell = ""             # 空 = $SHELL

[debug]
mode = "luajit"        # 默认调试引擎：luajit | lua
stop_on_entry = false
count_hook = 50000     # 暂停检查的指令间隔

[vcs]
backend = "auto"       # auto | git | builtin

[ui]
theme = "dark"
font_size = 14
tab_size = 4
```

**外部配置文件查找顺序**：`--config` → `LUAIDE_CONFIG` → `./luaide.toml` →
可执行文件同目录 → `~/.config/rustluaide/luaide.toml`。外部文件只需写要覆盖的字段
（与内置默认值合并）。

**优先级**（低 → 高）：内置 `luaide.toml` < 外部 TOML < 环境变量 < 命令行参数 <
IDE 设置界面保存的值（redb）。

环境变量：`LUAIDE_CONFIG`、`LUAIDE_ADDR`、`LUAIDE_WORKSPACE`、`LUAIDE_DATA`、
`LUAIDE_LUA`、`LUAIDE_LUAJIT`、`LUAIDE_SHELL`、`LUAIDE_VCS_BACKEND`、`LUAIDE_COUNT`、
`LUAIDE_LIBRARY_PATHS`（额外外部库源码目录）、`LUAIDE_NATIVE_LIB_PATHS`（额外动态库
目录，`:` 分隔，对应 `[paths].library`）。
`GET /api/config` 可查看生效配置；Settings（Ctrl+,）里显示当前配置文件路径。

---

## 调试

选中 Lua 文件按 `F5` 启动。后端把 `assets/agent.lua` 写入数据目录，用所选解释器
启动 agent，agent 通过 JSON-lines 与 `/ws/debug` 通信；后端用 `debug.sethook`
行钩子 + 计数钩子实现断点、单步与暂停。

### 解释器与传输

| 情况 | 传输 | 说明 |
| --- | --- | --- |
| `builtin`（嵌入 mlua VM，LuaJIT 构建） | LuaJIT FFI / TCP | 零外部依赖，支持运行中暂停 |
| `builtin`（嵌入 mlua VM，Lua 5.4 构建） | stdin/stdout | 断点、单步、栈、变量、协程均可用；**运行中暂停不可用** |
| 外部 LuaJIT 或装了 LuaSocket 的 Lua | TCP | 完整功能 |
| 纯 Lua（无 socket/FFI） | stdin/stdout 回退 | 同上，无运行中暂停 |

`resolve_interpreter` 会探测 PATH/绝对路径；解释器不存在时自动回退到内置 VM，
并在调试控制台提示，不会再出现 `No such file or directory` 导致调试失败。

### 线程（协程）

LuaJIT / Lua 5.4 的协程（`coroutine.create`、`coroutine.wrap`、`lua_newthread`）
会作为 thread 出现在侧栏和调试工具窗口，各自拥有调试钩子，因此协程内命中断点时
能显示正确的线程、栈和局部变量。原生 OS 线程拥有独立 `lua_State`，需要在每个
state 中加载 agent，当前版本未覆盖。

### 断点

断点按工作区存于 redb，显示在编辑器 gutter、调试侧栏；会话运行中修改会立即下发。

---

## 打开目录、右键菜单、定义与引用

- **打开目录**：`Ctrl+Shift+O`、File 菜单 "Open Folder…"、欢迎页卡片、命令面板。
  对话框可浏览目录、双击进入、或直接输入绝对路径；确认后切换工作区。
  项目树本身也有右键菜单（新建文件/文件夹、重命名、删除）。
- **编辑器右键菜单**：Go to Definition、Find References、Toggle Breakpoint、
  Copy / Cut / Paste / Select All、Save。
- **任意位置右键**：项目文件区空白处右键即可新建文件/文件夹/项目、打开目录、刷新；
  在具体文件或目录上右键还会额外出现重命名/删除。
- **查找引用**：`Alt+F7` 或右键菜单 / 命令面板，调用
  `POST /api/intel/references`，结果按文件分组显示在 "Find References" 侧栏，
  点击可跳转。
- **跳转定义**：`F12`，调用 `POST /api/intel/definition`，支持 `require` 模块别名解析。

---

## 快捷键

| 快捷键 | 动作 |
| --- | --- |
| `Ctrl+P` / `Ctrl+Shift+P` | 快速打开文件 / 命令面板 |
| `Ctrl+Shift+O` | 打开目录 |
| `Ctrl+Shift+N` | 新建 Lux 项目 |
| `Ctrl+S` | 保存 |
| `Ctrl+B` | 切换侧栏 |
| ``Ctrl+` `` | 切换终端 |
| `Ctrl+,` | 设置 |
| `Ctrl+W` / `Ctrl+Tab` | 关闭标签 / 下一个标签 |
| `Ctrl+Shift+E/F/G/D` | 项目 / 搜索 / 版本控制 / 调试 |
| `F5` | 调试（暂停时继续） |
| `Shift+F5` | 停止调试 |
| `Ctrl+F5` | 用嵌入 VM 运行 |
| `F9` | 切换断点 |
| `F10` / `F11` / `Shift+F11` | 单步跳过 / 进入 / 跳出 |
| `F12` | 跳转定义 |
| `Alt+F7` | 查找引用 |

---

## External Libraries

项目树底部的 "External Libraries" 节点按来源分组展示工作区之外的 Lua 源码：

| 来源 | 说明 |
| --- | --- |
| Lua / LuaJIT 系统库 | 解释器 `package.path`、`LUA_PATH`/`LUA_CPATH` 模板目录，以及 `/usr/{local/,}share/lua/5.x`、`/usr/{local/,}share/luajit-2.1` 等常见路径 |
| Lux 依赖 | 工作区 `.lux/<lua版本>/<hash-name@version>/src`，每个 rock 一组 |
| 自定义 / 第三方库 | 工作区 `lua_modules/`、`vendor/`、`deps/`、`rocks/`，以及 `LUAIDE_LIBRARY_PATHS` 指定的目录 |

- 每个文件用虚拟路径 `ext://<group-id>/<相对路径>` 标识，点击以**只读**方式打开
  （`Ctrl+S` 会提示只读，`PUT /api/file` 也拒绝写入）。
- 这些文件会加入符号索引：补全、`require("…")` 模块名、hover、`F12` 跳转定义和
  `Alt+F7` 查找引用都能命中它们；结果里的 `ext://…` 路径由
  `GET /api/libraries` / `GET /api/file?path=ext://…` 提供内容。
- 每组最多 500 个 `.lua`/`.luau` 文件，索引最多纳入 1200 个外部文件，避免拖慢小板。

## 内置 Lux 项目管理

Lux 能力以 `luaide lux` 子命令的形式编译进二进制，**不需要安装或调用外部 `lx`**：

```bash
luaide lux help
luaide lux new my-project --name my-project --description "A sample" --license MIT \
  --maintainer local --labels "cli,learning" --lua-versions ">=5.1" --main src
luaide lux add luassert ">=1.0"        # 写入 [dependencies]（-b/-t 为 build/test 依赖）
luaide lux remove luassert
luaide lux info                        # package/version/lua 与依赖数量
luaide lux tree                        # 列出 .lux 中已安装的 rock
luaide lux run [参数...]               # 用内置 Lua VM 运行 [run].args 入口
```

`new` 生成 `lux.toml`（`package`/`version`/`lua`、`[description]`、`[build]`、
`[dependencies]`、`[run]`）与 `src/main.lua`（或 `lua/main.lua`）。依赖声明、项目信息与
`.lux` 树查看都是内置实现；`run` 用嵌入的 mlua VM 并设置好 `package.path`，无需外部解释器。

Web IDE 的新建项目（File 菜单 / 欢迎页 / 命令面板 / `Ctrl+Shift+N` / 空白处右键）
调用同一份内置实现（`POST /api/projects/create`），创建后自动切换工作区并刷新
External Libraries。`GET /api/projects/lux` 报告内置版本、当前工作区是否为 Lux 项目。

### 动态库（ffi.load / C 模块）路径

LuaJIT 的 `ffi.load("foo.so")` 不带路径时走系统动态链接器（不会搜索当前目录），
`require` 加载 C 模块则看 `package.cpath`。LuaIDE 统一处理：

- **默认自动包含当前路径**：工作区目录、脚本所在目录、进程 cwd。
- **配置文件**：`[paths].library = ["lib", "/opt/board/lib"]`（相对路径基于工作区）。
- **环境变量**：`LUAIDE_NATIVE_LIB_PATHS=/opt/board/lib:./lib`。
- **命令行**：`--library-path /opt/board/lib`（可重复）。

这些目录会：① 追加到子进程 `LD_LIBRARY_PATH`（外部 LuaJIT / 调试 agent）；
② 前置到 `package.cpath`；③ 包装 `ffi.load`，让不带路径的库名在目录中按
`name` / `lib<name>.so` / `<name>.so` 等顺序查找。`GET /api/config` 的
`libraryPaths` 可查看生效的配置项。

### `require("ffi")` 递归 / C stack overflow

现象（常见于目标板上为语言服务器放的 `ffi.lua` 声明存根）：

```
/home/root/LuaJIT/arm32/ffi.lua:1: in main chunk
[C]: in function 'require'
...
C stack overflow
```

根因：`ffi` 是 LuaJIT 的内置 C 库，正常由 `package.preload["ffi"]` 提供；若
`package.path` 里先命中一个同名 `ffi.lua`，而它第一行又 `require("ffi")`，就会无限
递归 require 自己。

LuaIDE 侧已做防护：

- 调试 agent、`luaide lux run`、`Ctrl+F5 Run` 都不再通过文件查找解析 ffi：优先用
  `package.loaded["ffi"]` / `package.preload["ffi"]`；VM 没有内置 ffi 时安装一个
  preload 桩，给出清晰错误而不是递归。
- External Libraries 扫描会跳过"第一行 require 自己"的声明存根，避免误导补全/索引。
- `ffi` 只在 LuaJIT 下可用：需要用 `./build.sh` 之前以
  `--no-default-features --features luajit` 构建，或在 `luaide.toml` /
  `--luajit` 里配置外部 LuaJIT。

用户侧建议：

- **不要在运行时加载声明存根**。改名（如 `ffi_d.lua`）还不够，只要主脚本
  `require("ffi_d")` / `dofile` 它，第 1 行的 `require("ffi")` 仍会执行；声明文件应
  只含注解，供补全使用，不参与运行。
- 需要 `ffi` 时，用 `./build.sh --lua luajit --target <arm 目标>` 构建内置 LuaJIT 的
  二进制；或在 `luaide.toml` 的 `[interpreters].luajit` / `--luajit` 指定外部 LuaJIT
  用于调试。GUI 的 Run / `luaide lux run` / 内置调试 agent 在 luajit 引擎下都会加载
  FFI 标准库。
- LuaJIT 的 `_VERSION` 是 `Lua 5.1`，所以看到 "this VM embeds Lua 5.1" **不代表没用
  LuaJIT 引擎**；只有 "ffi requires LuaJIT; rebuild with ./build.sh --lua luajit"
  才表示当前是 lua54 引擎。
- 默认 lua54 引擎下 `require("ffi")` 会得到清晰错误而不是递归。

## 版本管理

- **git 后端**：使用 `git status`、`git log`、`git diff`、`git add/commit`、`git show`。
- **内置 VCS**（git 不存在，或 `[vcs].backend`/`--vcs`/`LUAIDE_VCS_BACKEND` 设为
  `builtin`）：每次提交把 `路径 → sha256` 的树与内容寻址 blob 存入 redb；
  status 对比工作树与 HEAD，diff 生成 unified diff，restore 可恢复单文件或整个提交。
  刻意保持简单（无分支/合并），适合不方便安装 git 的固件脚本。

两种后端在界面上统一：变更列表、提交信息、历史、差异查看、按文件/按提交恢复。

---

## 语言智能

- 补全：局部变量/参数、全局、工作区符号、表字段与方法、Lua/LuaJIT 内建函数、
  `require("…")` 模块名，以及 `local X = require("lib.mod")` 的别名成员补全。
- hover：内建函数签名、工作区符号详情。
- 定义跳转 / 文档符号（Structure 视图）/ 工作区引用查找。
- 诊断：用嵌入的 mlua VM 编译缓冲区，给出语法错误（Problems 面板与状态栏计数）。

索引是轻量的词法 + 符号提取启发式，不是完整类型检查器，优先保证小板上的低延迟。

---

## ARM 交叉编译

`build.sh` 参考 `cargo zigbuild` 的推荐用法：不手工覆盖 `CC_*`，由 cargo-zigbuild
提供 `zig cc` / `zig ar` wrapper（这是 vendored Lua/LuaJIT C 源码能正确交叉编译的关键）。

```bash
./build.sh                                        # 默认 aarch64-unknown-linux-musl
./build.sh --lua luajit --target armv7-unknown-linux-musleabihf  # 内置 LuaJIT，支持 ffi
./build.sh --target aarch64-unknown-linux-gnu
./build.sh --target host                          # 当前主机
```

**注意 `-t/--target` 只选交叉编译目标，选 Lua 引擎必须用 `-l/--lua`（或
`LUA_ENGINE`）**；误写 `./build.sh -t luajit` 会被兼容识别为 `-l luajit` 并提示。

`build.sh` 支持 `-l/--lua <lua54|luajit>`（或 `LUA_ENGINE`）选择内置 VM：
`luajit` 会传入 `--no-default-features --features luajit`，编译进 vendored LuaJIT，
使 Run / `luaide lux run` / 内置调试 agent 都能使用 `ffi`。交叉编译 ARM（含
ARMv7/ARM64 musl）时脚本会跳过 LuaJIT 自带 `luajit` CLI 的链接步骤（只需要
`libluajit.a`），避免 libunwind/compiler-rt 符号报错；静态产物已验证可用。

步骤：① `cd frontend && bun install && bun run build`；② `cargo zigbuild --release
--target <target> [引擎参数]`；③ 校验前端已内嵌、musl 目标为静态链接，并生成 `luaide-static/`。

部署到板子：

```bash
scp -r target/aarch64-unknown-linux-musl/release/luaide-static board:/opt/luaide
ssh board 'cd /opt/luaide && ./run.sh'
```

`deploy/luaide.service` 是 systemd 单元示例（建议用专用账号运行）。

`mlua` feature 决定**嵌入式 VM**（Run、诊断、内置调试 agent）的版本：

```bash
cargo build --no-default-features --features luajit   # 嵌入 LuaJIT
cargo build                                          # 嵌入 Lua 5.4（默认）
```

---

## HTTP / WebSocket API

| 端点 | 用途 |
| --- | --- |
| `/api/health`、`/api/info` | 健康检查与版本信息 |
| `/api/settings`、`/api/config`、`/api/workspaces/open` | 设置、生效配置、切换工作区 |
| `/api/tree`、`/api/file`、`/api/fs/*`、`/api/files`、`/api/search` | 文件与目录 |
| `/api/run` | 嵌入 VM 执行 |
| `/api/debug/start`、`/stop`、`/status`、`/command`、`/breakpoints` | 调试会话 |
| `/ws/debug`、`/ws/term` | 调试事件/命令、PTY 终端 |
| `/api/intel/complete`、`/hover`、`/definition`、`/symbols`、`/diagnostics`、`/references` | 语言智能 |
| `/api/libraries` | 外部库分组与 `ext://` 虚拟路径 |
| `/api/projects/lux`、`/api/projects/create` | 内置 Lux 信息、创建项目 |
| `/api/vcs/info`、`/status`、`/log`、`/diff`、`/commit`、`/restore` | 版本管理 |

所有 `/api/*` 与 `/ws/*` 之外的路径由内嵌前端处理（SPA 回退到 `index.html`）。

---

## 目录结构

```
.
├── assets/agent.lua          # 注入 lua/luajit 的调试 agent（编译进二进制）
├── build.rs                  # 检查/生成 frontend/dist 占位页
├── build.sh                  # 前端构建 + 交叉编译 + 打包唯一入口
├── Cargo.toml
├── luaide.toml               # 默认配置（也编译进二进制）
├── deploy/luaide.service     # systemd 单元示例
├── examples/demo/            # 协程调度示例工程
├── frontend/                 # React + TypeScript + CodeMirror + xterm.js
│   ├── dist/                 # 构建产物，由 include_dir! 内嵌
│   └── src/components/NewProjectDialog.tsx  # Lux 新建项目对话框
└── src/                      # Rust 后端
    ├── agent_runner.rs       # 内置解释器模式（--lua-agent）
    ├── embedded.rs           # include_dir! 前端服务
    ├── debug.rs              # 调试会话与 agent 协议
    ├── intel.rs              # 词法、符号索引、补全/定义/引用/诊断
    ├── libraries.rs          # 系统/Lux/第三方库发现与 ext:// 只读文件
    ├── lux.rs                # 内置 lux 子命令族（new/add/remove/info/tree/run）
    ├── vcs.rs                # git / 内置快照 VCS
    ├── config.rs             # TOML + 环境变量 + 命令行分层配置
    └── ...
```

---

## 限制与安全

- 纯 Lua 的 stdio 传输没有异步 I/O，**不支持运行中暂停**；目标板建议用 LuaJIT
  （`--no-default-features --features luajit` 构建）或安装 LuaSocket。
- 原生 OS 线程的独立 `lua_State` 暂不支持多 state 调试。
- External Libraries 中的文件只读；内置 `lux` 只管理项目声明与本地 `.lux` 树，
  不实现远程 rock 下载/安装（需要安装依赖时仍可用官方 `lux-cli`）。
- 智能提示是启发式索引；诊断使用嵌入 VM 的语法，LuaJIT 专有语法在以 Lua 5.4
  构建的二进制上可能被标记。
- 服务**没有鉴权**，且能启动 shell 与解释器。板子暴露在不可信网络时请绑定
  `127.0.0.1` 并用 SSH 隧道，或置于带认证的反向代理之后；生产环境用专用账号运行。
