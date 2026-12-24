#!/bin/sh
# Tests the heartbeat rules with stock Rust. With a path as argument it also builds them for the website.
# This is not a Rattle build and proves nothing.
set -eu
out=${1:+$(realpath -m "$1")}
cd "$(dirname "$0")/../heartbeat/host"
rustc --version
cargo test --locked --release 2>&1 | grep -E '^test [a-z0-9_]+ \.\.\. |^test result: .* [1-9][0-9]* passed|^error|panicked'
[ -n "$out" ] || exit 0
rustup target add wasm32-unknown-unknown >/dev/null 2>&1
cargo rustc --quiet --locked --release --lib --target wasm32-unknown-unknown --crate-type cdylib \
  --config 'profile.release.opt-level="z"' --config 'profile.release.lto=true' \
  --config 'profile.release.panic="abort"' --config 'profile.release.strip=true' --config 'profile.release.codegen-units=1'
cp target/wasm32-unknown-unknown/release/heartbeat_host.wasm "$out"
