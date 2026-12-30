#!/usr/bin/env bash
# 从本仓库源码构建网页打包器所需的 wasm 引擎，输出 web/maker.js 与 web/maker_bg.wasm。
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --locked --target wasm32-unknown-unknown \
  --manifest-path MakerDesktop/Cargo.toml --bin GridMaker

wasm-bindgen --target web --out-dir web --out-name maker \
  MakerDesktop/target/wasm32-unknown-unknown/release/GridMaker.wasm
