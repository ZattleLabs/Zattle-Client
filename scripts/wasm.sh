#!/bin/sh
# Compiles the rule for the website with stock Rust. The output path is the first argument.
set -eu
out=$(realpath -m "${1:-difficulty.wasm}")
cd "$(dirname "$0")/../client/difficulty/host"
rustup target add wasm32-unknown-unknown >/dev/null 2>&1
cargo rustc --locked --release --lib --target wasm32-unknown-unknown --crate-type cdylib \
  --config 'profile.release.opt-level="z"' --config 'profile.release.lto=true' \
  --config 'profile.release.panic="abort"' --config 'profile.release.strip=true' --config 'profile.release.codegen-units=1'
cp target/wasm32-unknown-unknown/release/difficulty_host.wasm "$out"
sha256sum "$out"
