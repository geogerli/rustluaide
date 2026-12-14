#!/usr/bin/env bash
# 构建前端并交叉编译单文件静态二进制（前端由 include_dir! 打进二进制）。
#   ./build.sh                              # aarch64-unknown-linux-musl（默认）
#   ./build.sh --target host                 # 当前主机版本
#   ./build.sh -t armv7-unknown-linux-musleabihf
#   TARGET=host ./build.sh                   # 也支持环境变量
#   ./build.sh --help
set -euo pipefail

cd "$(dirname "$0")"

usage() {
  cat <<'EOF'
用法: ./build.sh [选项] [目标]

构建前端 (React + Vite) 并编译后端；前端通过 include_dir! 无条件打进二进制，
因此产物为单个可执行文件，运行时不需要 frontend/dist。

选项:
  -t, --target <目标>   交叉编译目标，或 host（当前主机）
  -h, --help            显示本帮助

支持的目标:
  aarch64-unknown-linux-musl        (默认，ARM64 静态)
  armv7-unknown-linux-musleabihf    (ARMv7 静态)
  aarch64-unknown-linux-gnu         (ARM64 glibc)
  armv7-unknown-linux-gnueabihf     (ARMv7 glibc)
  x86_64-unknown-linux-musl        (x86_64 静态)
  host                             (当前主机版本)

也可用环境变量 TARGET=<目标> ./build.sh。
EOF
}

TARGET="${TARGET:-aarch64-unknown-linux-musl}"
while [ "$#" -gt 0 ]; do
  case "$1" in
    -h|--help) usage; exit 0 ;;
    -t|--target)
      [ "$#" -ge 2 ] || { echo "错误: $1 需要参数" >&2; exit 1; }
      TARGET="$2"; shift 2 ;;
    -*)
      echo "错误: 未知选项 $1（用 --help 查看用法）" >&2; exit 1 ;;
    *) TARGET="$1"; shift ;;
  esac
done

case "$TARGET" in
  host|aarch64-unknown-linux-musl|armv7-unknown-linux-musleabihf|aarch64-unknown-linux-gnu|armv7-unknown-linux-gnueabihf|x86_64-unknown-linux-musl) ;;
  *) echo "错误: 不支持的目标 $TARGET（用 --help 查看支持列表）" >&2; exit 1 ;;
esac

if ! command -v bun >/dev/null 2>&1; then
  echo "错误: 未找到 bun，请先安装 https://bun.sh" >&2
  exit 1
fi

echo "==> [1/2] 构建前端 (React + Vite)"
(
  cd frontend
  bun install
  bun run build
)

echo "==> [2/2] 编译后端 (TARGET=$TARGET)"
if [ "$TARGET" = "host" ]; then
  cargo build --release
  BIN="target/release/rustluaide"
else
  if ! command -v zig >/dev/null 2>&1; then
    echo "错误: 未找到 zig，cargo zigbuild 需要 zig 在 PATH 中" >&2
    exit 1
  fi
  if ! cargo zigbuild --help >/dev/null 2>&1; then
    echo "错误: 未安装 cargo-zigbuild，请执行 cargo install cargo-zigbuild" >&2
    exit 1
  fi
  if [ ! -d "$(rustc --print target-libdir --target "$TARGET")" ]; then
    echo "错误: 缺少 ${TARGET} 的 Rust std，请执行 rustup target add ${TARGET}" >&2
    exit 1
  fi
  cargo zigbuild --release --target "$TARGET"
  BIN="target/$TARGET/release/rustluaide"
fi

echo "==> 构建完成: $BIN"
ls -lh "$BIN"
if command -v file >/dev/null 2>&1; then
  file "$BIN"
fi

if ! grep -aq "LuaIDE" "$BIN"; then
  echo "错误: 前端未打包进二进制" >&2
  exit 1
fi
case "$TARGET" in
  *musl*)
    if ! file "$BIN" | grep -q "statically linked"; then
      echo "错误: musl 产物不是静态二进制" >&2
      exit 1
    fi ;;
esac

OUT="$(dirname "$BIN")/luaide-static"
mkdir -p "$OUT"
cp "$BIN" "$OUT/luaide"
cp luaide.toml "$OUT/luaide.toml"
cat > "$OUT/run.sh" <<'EOS'
#!/bin/sh
# 可选：同目录 luaide.toml 会覆盖二进制内置的默认配置。
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$DIR/luaide.toml" ] && [ -z "${LUAIDE_CONFIG:-}" ]; then
  LUAIDE_CONFIG="$DIR/luaide.toml"
  export LUAIDE_CONFIG
fi
export LUAIDE_WORKSPACE="${LUAIDE_WORKSPACE:-$PWD}"
export LUAIDE_DATA="${LUAIDE_DATA:-$DIR/data}"
exec "$DIR/luaide"
EOS
chmod +x "$OUT/run.sh"
echo "==> 单文件产物: $OUT/luaide （可单独拷贝，luaide.toml 仅用于可选覆盖）"
