#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rustc -Vv
test "$(head -1 client/src/main.rt)" = '#![dialect(Rust)]'
tail -n +2 client/src/main.rt > "$tmp/main.rs"
rustc --edition 2021 "$tmp/main.rs" -o "$tmp/metadata"
"$tmp/metadata" > "$tmp/out"
diff -u examples/expected.txt "$tmp/out"
cat "$tmp/out"
cat tests/metadata.rs >> "$tmp/main.rs"
cp modules/header.rs "$tmp/header.rs"
cat tests/header.rs >> "$tmp/main.rs"
rustc --edition 2021 --test "$tmp/main.rs" -o "$tmp/tests"
"$tmp/tests" --test-threads=1
