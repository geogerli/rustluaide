#!/usr/bin/env bash
# Build ONE statically linked LuaIDE executable with the React frontend
# compiled into it. No separate frontend/dist or luaide.toml is required at
# runtime (an external luaide.toml is optional).
#
#   ./scripts/build-static.sh x86_64-unknown-linux-musl    # runs on this host
#   ./scripts/build-static.sh aarch64-unknown-linux-musl   # ARM64 board
#   ./scripts/build-static.sh armv7-unknown-linux-musleabihf
#
# Requirements: rustup, cargo-zigbuild, zig, bun, file, grep.
set -euo pipefail

cd "$(dirname "$0")/.."

TARGET="${1:-aarch64-unknown-linux-musl}"

case "$TARGET" in
  x86_64-unknown-linux-musl|aarch64-unknown-linux-musl|armv7-unknown-linux-musleabihf) ;;
  *)
    echo "unsupported static target: $TARGET" >&2
    echo "use: x86_64-unknown-linux-musl, aarch64-unknown-linux-musl," >&2
    echo "     armv7-unknown-linux-musleabihf" >&2
    exit 1
    ;;
esac

for tool in cargo-zigbuild zig bun file; do
  command -v "$tool" >/dev/null || { echo "$tool is required" >&2; exit 1; }
done

echo "==> building frontend"
(
  cd frontend
  bun install --frozen-lockfile 2>/dev/null || bun install
  bun run build
)

rustup target add "$TARGET" >/dev/null 2>&1 || true
if [ ! -d "$(rustc --print target-libdir --target "$TARGET")" ]; then
  echo "ERROR: Rust std for ${TARGET} is missing." >&2
  echo "Install it with: rustup target add ${TARGET}" >&2
  echo "If your rustup mirror does not have the component, use:" >&2
  echo "  RUSTUP_DIST_SERVER=https://static.rust-lang.org rustup target add ${TARGET}" >&2
  exit 1
fi

echo "==> building single static binary for ${TARGET}"
cargo zigbuild --release --target "$TARGET" --features embed-frontend

BIN="target/${TARGET}/release/rustluaide"
file "$BIN"
if ! file "$BIN" | grep -q "statically linked"; then
  echo "ERROR: binary is not statically linked" >&2
  exit 1
fi
if ! grep -aq "LuaIDE" "$BIN"; then
  echo "ERROR: frontend assets were not embedded" >&2
  exit 1
fi

OUT="target/${TARGET}/release/luaide-static"
rm -rf "$OUT"
mkdir -p "$OUT"
cp "$BIN" "$OUT/luaide"
cp luaide.toml "$OUT/luaide.toml"

cat > "$OUT/run.sh" <<'EOS'
#!/bin/sh
# The binary already contains frontend/dist and the default luaide.toml.
# luaide.toml next to this script is optional and overrides those defaults.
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

echo
echo "==> single static binary: $OUT/luaide"
echo "    size: $(du -h "$OUT/luaide" | cut -f1)"
echo "    run:  $OUT/run.sh   (or copy just the 'luaide' file anywhere)"
