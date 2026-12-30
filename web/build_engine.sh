#!/usr/bin/env bash
# 从本仓库源码构建网页打包器所需的 wasm 引擎，输出 web/maker.js 与 web/maker_bg.wasm。
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "缺少 wasm-bindgen：请先运行 cargo install wasm-bindgen-cli（版本需与 Cargo.lock 里的 wasm-bindgen 一致）" >&2
  exit 1
fi

cargo build --release --locked --target wasm32-unknown-unknown \
  --manifest-path MakerDesktop/Cargo.toml --bin GridMaker

wasm-bindgen --target web --out-dir web --out-name maker \
  MakerDesktop/target/wasm32-unknown-unknown/release/GridMaker.wasm
