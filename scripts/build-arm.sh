#!/usr/bin/env bash
# Cross-compile the LuaIDE backend for an ARM target board and package the
# frontend next to it.
#
#   ./scripts/build-arm.sh aarch64-unknown-linux-gnu
#   ./scripts/build-arm.sh armv7-unknown-linux-gnueabihf
#
# For ONE statically linked executable with the frontend compiled in, use
# ./scripts/build-static.sh instead.
#
# Requirements: rustup, cargo-zigbuild, zig, bun.
set -euo pipefail

cd "$(dirname "$0")/.."

TARGET="${1:-aarch64-unknown-linux-gnu}"

case "$TARGET" in
  aarch64-unknown-linux-gnu)        ZIG_TARGET="aarch64-linux-gnu" ;;
  aarch64-unknown-linux-musl)       ZIG_TARGET="aarch64-linux-musl" ;;
  armv7-unknown-linux-gnueabihf)    ZIG_TARGET="arm-linux-gnueabihf" ;;
  armv7-unknown-linux-musleabihf)   ZIG_TARGET="arm-linux-musleabihf" ;;
  arm-unknown-linux-gnueabihf)      ZIG_TARGET="arm-linux-gnueabihf" ;;
  *)
    echo "unsupported target: $TARGET" >&2
    echo "use one of: aarch64-unknown-linux-gnu, aarch64-unknown-linux-musl," >&2
    echo "            armv7-unknown-linux-gnueabihf, armv7-unknown-linux-musleabihf" >&2
    exit 1
    ;;
esac

command -v cargo-zigbuild >/dev/null || { echo "cargo-zigbuild is required: cargo install cargo-zigbuild" >&2; exit 1; }
command -v zig >/dev/null || { echo "zig is required (0.17+)" >&2; exit 1; }
command -v bun >/dev/null || { echo "bun is required for the frontend build" >&2; exit 1; }

rustup target add "$TARGET" >/dev/null 2>&1 || true

# cargo-zigbuild installs its own `zig cc` / `zig ar` wrappers for cc-rs,
# including the correct target triple normalisation. Overriding CC_* here
# conflicts with that wrapper, so we let cargo-zigbuild handle the C toolchain
# (this is what makes the vendored Lua / LuaJIT sources cross-compile).
echo "==> building backend for ${TARGET} (zig target ${ZIG_TARGET})"
cargo zigbuild --release --target "$TARGET"

echo "==> building frontend"
(
  cd frontend
  bun install --frozen-lockfile 2>/dev/null || bun install
  bun run build
)

OUT="target/${TARGET}/release/luaide-arm"
rm -rf "$OUT"
mkdir -p "$OUT/frontend"
cp "target/${TARGET}/release/rustluaide" "$OUT/rustluaide"
cp -r frontend/dist "$OUT/frontend/dist"

cat > "$OUT/run.sh" <<'EOS'
#!/bin/sh
# Start LuaIDE on the target board. Override any of these variables as needed.
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
export LUAIDE_STATIC="${LUAIDE_STATIC:-$DIR/frontend/dist}"
export LUAIDE_DATA="${LUAIDE_DATA:-$DIR/data}"
export LUAIDE_WORKSPACE="${LUAIDE_WORKSPACE:-$PWD}"
export LUAIDE_ADDR="${LUAIDE_ADDR:-0.0.0.0:7070}"
export LUAIDE_LUA="${LUAIDE_LUA:-lua}"
export LUAIDE_LUAJIT="${LUAIDE_LUAJIT:-luajit}"
exec "$DIR/rustluaide"
EOS
chmod +x "$OUT/run.sh"


echo
echo "==> packaged: $OUT"
echo "    copy '$OUT' to the board and run ./run.sh"
