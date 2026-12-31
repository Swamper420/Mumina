#!/usr/bin/env bash
# Builds `mumina-web-core` (wasm32-unknown-unknown) via wasm-bindgen and packages the zero-Node
# Dark Aero Web / iOS PWA into `apps/web/dist/` for embedding into `mumina-server --features web`.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WEB_SRC="$ROOT_DIR/apps/web"
WEB_DIST="$WEB_SRC/dist"

if ! rustup target list --installed | grep -qx "wasm32-unknown-unknown"; then
  echo "error: missing Rust target wasm32-unknown-unknown." >&2
  echo "Run: rustup target add wasm32-unknown-unknown" >&2
  exit 1
fi

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "error: wasm-bindgen-cli is not installed." >&2
  echo "Run: cargo install wasm-bindgen-cli" >&2
  exit 1
fi

echo "==> Building mumina-web-core (wasm32-unknown-unknown, release)..."
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' \
  cargo build \
    --manifest-path "$ROOT_DIR/Cargo.toml" \
    -p mumina-web-core \
    --target wasm32-unknown-unknown \
    --release

WASM_IN="$ROOT_DIR/target/wasm32-unknown-unknown/release/mumina_web_core.wasm"
rm -rf "$WEB_DIST"
mkdir -p "$WEB_DIST/pkg"

echo "==> Running wasm-bindgen..."
wasm-bindgen \
  --target web \
  --out-dir "$WEB_DIST/pkg" \
  --no-typescript \
  "$WASM_IN"

WASM_OUT="$WEB_DIST/pkg/mumina_web_core_bg.wasm"
if command -v wasm-opt >/dev/null 2>&1; then
  echo "==> Optimizing Wasm with wasm-opt -Oz..."
  wasm-opt -Oz "$WASM_OUT" -o "$WASM_OUT"
else
  echo "==> Skipping wasm-opt (not installed; install binaryen for smaller .wasm bundles)"
fi

echo "==> Copying static Dark Aero PWA assets..."
for item in index.html manifest.webmanifest sw.js styles.css icon.svg icon-maskable.png js; do
  if [ -e "$WEB_SRC/$item" ]; then
    cp -R "$WEB_SRC/$item" "$WEB_DIST/$item"
  fi
done

echo "==> Done! Packaged PWA in $WEB_DIST"
echo "    Build server with: cargo build -p mumina-server --features web --release"
