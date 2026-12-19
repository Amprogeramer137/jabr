#!/usr/bin/env bash
# Build the browser / Android WebView bundle.
#
#   scripts/build-web.sh [output-dir]     (default: dist/web)
#
# The wasm-bindgen CLI must match the wasm-bindgen crate in Cargo.lock.  The
# script reads that version and downloads the matching prebuilt binary into
# .tools/ when wasm-bindgen is not already installed.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

OUT="${1:-$ROOT/dist/web}"
WB_VERSION="$(awk '
  $0 == "name = \"wasm-bindgen\"" { found = 1; next }
  found && /^version = / { gsub(/version = "|"/, ""); print; exit }
' Cargo.lock)"
if [ -z "${WB_VERSION:-}" ]; then
  echo "Could not read the wasm-bindgen version from Cargo.lock" >&2
  exit 1
fi

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) WB_TRIPLE="aarch64-apple-darwin" ;;
  Darwin-x86_64) WB_TRIPLE="x86_64-apple-darwin" ;;
  Linux-x86_64) WB_TRIPLE="x86_64-unknown-linux-musl" ;;
  Linux-aarch64) WB_TRIPLE="aarch64-unknown-linux-musl" ;;
  *)
    echo "Unsupported host: $(uname -s)-$(uname -m)" >&2
    exit 1
    ;;
esac

WB="${WASM_BINDGEN:-}"
if [ -z "$WB" ]; then
  if command -v wasm-bindgen >/dev/null 2>&1; then
    WB="$(command -v wasm-bindgen)"
  else
    WB_DIR="$ROOT/.tools/wasm-bindgen-$WB_VERSION-$WB_TRIPLE"
    WB="$WB_DIR/wasm-bindgen"
    if [ ! -x "$WB" ]; then
      echo "Downloading wasm-bindgen $WB_VERSION ($WB_TRIPLE)…"
      mkdir -p "$ROOT/.tools"
      ARCHIVE="$ROOT/.tools/wasm-bindgen-$WB_VERSION-$WB_TRIPLE.tar.gz"
      URL="https://github.com/rustwasm/wasm-bindgen/releases/download/$WB_VERSION/wasm-bindgen-$WB_VERSION-$WB_TRIPLE.tar.gz"
      curl -fsSL "$URL" -o "$ARCHIVE"
      tar -xzf "$ARCHIVE" -C "$ROOT/.tools"
      rm -f "$ARCHIVE"
    fi
  fi
fi

"$WB" --version

echo "Building jabr for wasm32-unknown-unknown (release)…"
# Optimise the web bundle for download size and Android memory use; desktop
# builds keep the default release optimisation level.
CARGO_PROFILE_RELEASE_OPT_LEVEL="${JABR_WASM_OPT_LEVEL:-z}" \
  cargo build --release --locked --target wasm32-unknown-unknown --bin jabr

rm -rf "$OUT"
mkdir -p "$OUT"
"$WB" \
  --target web \
  --no-typescript \
  --out-dir "$OUT" \
  --out-name jabr \
  "target/wasm32-unknown-unknown/release/jabr.wasm"
cp web/index.html "$OUT/index.html"

echo "Web bundle ready: $OUT"
ls -lh "$OUT"
