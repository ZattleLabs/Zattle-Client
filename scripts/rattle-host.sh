#!/bin/sh
# Tests the Rattle sources with stock Rust. The Rust dialect is close enough to Rust for that.
# This is not a Rattle build: nothing is proved, and the Rattle compiler may still refuse the code.
set -eu
cd "$(dirname "$0")/../client/difficulty/host"
rustc --version
cargo test --locked --release 2>&1 | grep -E '^test [a-z0-9_]+ \.\.\. |^test result: .* [1-9][0-9]* passed|^error|panicked'
cargo run --quiet --locked --release < ../../../fixtures/difficulty.csv
