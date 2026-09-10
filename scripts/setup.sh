#!/usr/bin/env bash
# Official tool installation commands; no system packages or profiles are changed.
set -euo pipefail
KAMI_PACKAGE="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$KAMI_PACKAGE"
if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
  echo "Supported setup target: Linux/WSL x86_64. See README." >&2; exit 1
fi
for tool in cargo uv curl tar sha256sum rsvg-convert fc-match; do
  command -v "$tool" >/dev/null || { echo "Missing: $tool. Read references/installation.md." >&2; exit 1; }
done
export CARGO_TARGET_DIR="$KAMI_PACKAGE/target"
export UV_CACHE_DIR="$KAMI_PACKAGE/runtime/uv-cache"
export UV_PYTHON_INSTALL_DIR="$KAMI_PACKAGE/runtime/python"
export UV_PYTHON_PREFERENCE=only-managed
export PYTHONUTF8=1 PYTHONDONTWRITEBYTECODE=1
export PUPPETEER_CACHE_DIR="$KAMI_PACKAGE/runtime/browser-cache"
mkdir -p runtime/downloads
if [ ! -x runtime/node/bin/node ]; then
  if [ -e runtime/node ]; then
    echo "Incomplete runtime/node exists. Move it aside after inspection, then retry." >&2; exit 1
  fi
  curl -fL --proto '=https' --tlsv1.2 https://nodejs.org/dist/v24.15.0/node-v24.15.0-linux-x64.tar.xz -o runtime/downloads/node-v24.15.0-linux-x64.tar.xz
  curl -fL --proto '=https' --tlsv1.2 https://nodejs.org/dist/v24.15.0/SHASUMS256.txt -o runtime/downloads/SHASUMS256.txt
  (cd runtime/downloads && sha256sum --check --ignore-missing SHASUMS256.txt)
  mkdir runtime/node
  tar -xJf runtime/downloads/node-v24.15.0-linux-x64.tar.xz --strip-components=1 -C runtime/node
fi
test "$(runtime/node/bin/node --version)" = v24.15.0
export PATH="$KAMI_PACKAGE/runtime/node/bin:$PATH"
uv sync --project runtime --locked --python 3.12
PUPPETEER_SKIP_DOWNLOAD=true node runtime/node/lib/node_modules/npm/bin/npm-cli.js ci --prefix runtime --cache runtime/npm-cache
node runtime/node_modules/puppeteer/install.mjs
cargo build --release --locked --manifest-path Cargo.toml
target/release/kami-ko doctor
echo "Setup complete. Executable: $KAMI_PACKAGE/target/release/kami-ko" >&2
