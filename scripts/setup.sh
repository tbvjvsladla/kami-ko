#!/usr/bin/env bash
# Official tool installation commands; no system packages or profiles are changed.
set -euo pipefail
ORIG_PWD="$PWD"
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
    echo "Ubuntu 22.04 hint: install build-essential unzip fontconfig librsvg2-bin libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz0b libasound2 libatk-bridge2.0-0 libnss3 libgbm1 and Node.js 20 or 22+." >&2
  else
    echo "Ubuntu 24.04+/Debian hint: install build-essential unzip fontconfig librsvg2-bin libpango-1.0-0 libpangoft2-1.0-0 libcairo2 libharfbuzz-subset0 libasound2t64 libatk-bridge2.0-0 libnss3 libgbm1 and Node.js 20 or 22+." >&2
  fi
  echo "Read references/installation.md for OS-specific commands." >&2
}

NODE_BIN=""
NODE_DIR=""
if [ -n "${KAMI_NODE:-}" ]; then
  if [[ "$KAMI_NODE" == /* ]]; then
    if [ -f "$KAMI_NODE" ] && [ -x "$KAMI_NODE" ]; then
      NODE_DIR="$(cd -- "$(dirname -- "$KAMI_NODE")" && pwd)"
      NODE_BIN="${NODE_DIR%/}/$(basename -- "$KAMI_NODE")"
    fi
  elif [[ "$KAMI_NODE" == */* ]]; then
    candidate="$ORIG_PWD/$KAMI_NODE"
    if [ -f "$candidate" ] && [ -x "$candidate" ]; then
      NODE_DIR="$(cd -- "$(dirname -- "$candidate")" && pwd)"
      NODE_BIN="${NODE_DIR%/}/$(basename -- "$candidate")"
    fi
  elif [ -f "$ORIG_PWD/$KAMI_NODE" ] && [ -x "$ORIG_PWD/$KAMI_NODE" ]; then
    NODE_DIR="$(cd -- "$ORIG_PWD" && pwd)"
    NODE_BIN="${NODE_DIR%/}/$KAMI_NODE"
  elif resolved="$(type -P -- "$KAMI_NODE" 2>/dev/null)" && [ -f "$resolved" ] && [ -x "$resolved" ]; then
    NODE_DIR="$(cd -- "$(dirname -- "$resolved")" && pwd)"
    NODE_BIN="${NODE_DIR%/}/$(basename -- "$resolved")"
  fi
  if [ -z "$NODE_BIN" ]; then
    echo "KAMI_NODE is not an executable node binary: $KAMI_NODE" >&2
    print_os_hint
    exit 1
  fi
  export KAMI_NODE="$NODE_BIN"
  export PATH="$NODE_DIR:$PATH"
else
  if resolved="$(type -P node 2>/dev/null)" && [ -f "$resolved" ] && [ -x "$resolved" ]; then
    NODE_DIR="$(cd -- "$(dirname -- "$resolved")" && pwd)"
    NODE_BIN="${NODE_DIR%/}/$(basename -- "$resolved")"
  fi
fi

NPM_BIN=""
if [ -n "$NODE_DIR" ] && [ -f "$NODE_DIR/npm" ] && [ -x "$NODE_DIR/npm" ]; then
  NPM_BIN="$NODE_DIR/npm"
elif resolved_npm="$(type -P npm 2>/dev/null)" && [ -f "$resolved_npm" ] && [ -x "$resolved_npm" ]; then
  NPM_BIN="$resolved_npm"
fi

missing=()
for tool in cargo rustc cc uv unzip rsvg-convert fc-match; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    missing+=("$tool")
  fi
done
if [ -z "$NODE_BIN" ]; then
  missing+=("node")
fi
if [ -z "$NPM_BIN" ]; then
  missing+=("npm")
fi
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

NODE_VERSION="$("$NODE_BIN" --version)"
NODE_MAJOR=""
if [[ "$NODE_VERSION" =~ ^v?([0-9]+)\. ]]; then
  NODE_MAJOR="${BASH_REMATCH[1]}"
fi
if ! [[ "$NODE_MAJOR" =~ ^[0-9]+$ ]] || [ "$NODE_MAJOR" -lt 20 ] || [ "$NODE_MAJOR" -eq 21 ]; then
  echo "Unsupported Node.js version: $NODE_VERSION. Install Node.js 20 LTS or 22+ (Puppeteer 25.x recommends 22.12+)." >&2
  exit 1
fi

rust_version="$(rustc --version)"
if ! [[ "$rust_version" =~ ^rustc\ ([0-9]+)\.([0-9]+)\. ]] ||
   (( BASH_REMATCH[1] < 1 || (BASH_REMATCH[1] == 1 && BASH_REMATCH[2] < 85) )); then
  echo "Unsupported rustc: $rust_version. Install Rust 1.85+ and check PATH." >&2
  exit 1
fi

export CARGO_TARGET_DIR="$KAMI_PACKAGE/target"
export UV_CACHE_DIR="$KAMI_PACKAGE/runtime/uv-cache"
export UV_PYTHON_INSTALL_DIR="$KAMI_PACKAGE/runtime/python"
export UV_PYTHON_PREFERENCE=managed
export PYTHONUTF8=1 PYTHONDONTWRITEBYTECODE=1
export PUPPETEER_CACHE_DIR="$KAMI_PACKAGE/runtime/browser-cache"

export UV_PROJECT_ENVIRONMENT="$KAMI_PACKAGE/runtime/.venv"
uv sync --project runtime
unset PUPPETEER_SKIP_DOWNLOAD
PUPPETEER_SKIP_DOWNLOAD=true "$NPM_BIN" install --prefix runtime --cache runtime/npm-cache || {
  echo "npm install failed. Check network and runtime/npm-cache, then rerun scripts/setup.sh." >&2
  exit 1
}
if ! "$NODE_BIN" runtime/node_modules/puppeteer/install.mjs; then
  echo "Puppeteer browser install failed. Inspect runtime/browser-cache, move any incomplete cache aside, confirm unzip and network access, then rerun scripts/setup.sh. See references/installation.md." >&2
  exit 1
fi
if ! "$NODE_BIN" --input-type=module -e "import {existsSync} from 'node:fs'; import {createRequire} from 'node:module'; import {pathToFileURL} from 'node:url'; import {resolve} from 'node:path'; const req = createRequire(pathToFileURL(resolve('runtime/package.json'))); const {default: puppeteer} = await import(pathToFileURL(req.resolve('puppeteer'))); const exe = await puppeteer.executablePath(); if (!exe || !existsSync(exe)) process.exit(1);" >/dev/null 2>&1; then
  echo "Puppeteer browser executable is missing in runtime/browser-cache. Inspect and move runtime/browser-cache aside, confirm unzip is installed, then rerun scripts/setup.sh. See references/installation.md." >&2
  exit 1
fi
cargo build --release --manifest-path Cargo.toml
target/release/kami-ko --root "$KAMI_PACKAGE" doctor || {
  echo "doctor failed. Check native libraries, fonts and Puppeteer runtime/browser-cache, then rerun scripts/setup.sh." >&2
  print_os_hint
  exit 1
}
echo "Setup complete. Executable: $KAMI_PACKAGE/target/release/kami-ko" >&2
