#!/usr/bin/env bash
# Official tool installation commands; no system packages or profiles are changed.
set -euo pipefail
KAMI_PACKAGE="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$KAMI_PACKAGE"
if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
  echo "Supported setup target: Linux/WSL x86_64. See README." >&2; exit 1
fi

print_os_hint() {
  local os_id="" os_ver=""
  if [ -r /etc/os-release ]; then
    os_id="$(awk -F= '$1=="ID"{gsub(/"/,"",$2); print $2; exit}' /etc/os-release)"
    os_ver="$(awk -F= '$1=="VERSION_ID"{gsub(/"/,"",$2); print $2; exit}' /etc/os-release)"
  fi
  if [ "$os_id" = "ubuntu" ] && [ "${os_ver%%.*}" = "22" ]; then
    echo "Ubuntu 22.04 hint: install build-essential unzip fontconfig librsvg2-bin libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz0b libasound2 libatk-bridge2.0-0 libnss3 libgbm1 and Node.js >=20." >&2
  else
    echo "Ubuntu 24.04+/Debian hint: install build-essential unzip fontconfig librsvg2-bin libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz-subset0 libasound2t64 libatk-bridge2.0-0 libnss3 libgbm1 and Node.js >=20." >&2
  fi
  echo "Read references/installation.md for OS-specific commands." >&2
}

missing=()
for tool in cargo uv node npm unzip rsvg-convert fc-match; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    missing+=("$tool")
  fi
done
if [ "${#missing[@]}" -gt 0 ]; then
  echo "Missing required tools: ${missing[*]}." >&2
  for tool in "${missing[@]}"; do
    if [ "$tool" = "cargo" ] && [ -x "$HOME/.cargo/bin/cargo" ]; then
      echo "Rust/cargo exists under \$HOME/.cargo/bin but is not in PATH. Run: source \"\$HOME/.cargo/env\"" >&2
    fi
  done
  print_os_hint
  exit 1
fi

NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]')"
if ! [[ "$NODE_MAJOR" =~ ^[0-9]+$ ]] || [ "$NODE_MAJOR" -lt 20 ] || [ "$NODE_MAJOR" -eq 21 ]; then
  echo "Unsupported Node.js version: $(node --version). Install Node.js 20 LTS or 22+ (Puppeteer 25.x recommends 22.12+)." >&2
  exit 1
fi

export CARGO_TARGET_DIR="$KAMI_PACKAGE/target"
export UV_CACHE_DIR="$KAMI_PACKAGE/runtime/uv-cache"
export UV_PYTHON_INSTALL_DIR="$KAMI_PACKAGE/runtime/python"
export UV_PYTHON_PREFERENCE=managed
export PYTHONUTF8=1 PYTHONDONTWRITEBYTECODE=1
export PUPPETEER_CACHE_DIR="$KAMI_PACKAGE/runtime/browser-cache"

uv sync --project runtime
PUPPETEER_SKIP_DOWNLOAD=true npm install --prefix runtime --cache runtime/npm-cache
if ! node runtime/node_modules/puppeteer/install.mjs; then
  echo "Puppeteer browser install failed. Inspect runtime/browser-cache, move any incomplete cache aside, confirm unzip and network access, then rerun scripts/setup.sh. See references/installation.md." >&2
  exit 1
fi
if ! node --input-type=module -e "import {existsSync} from 'node:fs'; import {createRequire} from 'node:module'; import {pathToFileURL} from 'node:url'; import {resolve} from 'node:path'; const req = createRequire(pathToFileURL(resolve('runtime/package.json'))); const {default: puppeteer} = await import(pathToFileURL(req.resolve('puppeteer'))); const exe = await puppeteer.executablePath(); if (!exe || !existsSync(exe)) process.exit(1);" >/dev/null 2>&1; then
  echo "Puppeteer browser executable is missing in runtime/browser-cache. Inspect and move runtime/browser-cache aside, confirm unzip is installed, then rerun scripts/setup.sh. See references/installation.md." >&2
  exit 1
fi
cargo build --release --manifest-path Cargo.toml
target/release/kami-ko doctor
echo "Setup complete. Executable: $KAMI_PACKAGE/target/release/kami-ko" >&2
