#!/bin/sh
# M3 checks: tests, lints, then a recorded import and a simulated torn write.
set -eu
cd "$(dirname "$0")/../chain"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
rustc -V
cargo test --locked -- --test-threads=1 > "$tmp/tests" 2>&1 || { cat "$tmp/tests"; exit 1; }
grep -E '^test [a-z0-9_]+ |^test result: ok\. [1-9]' "$tmp/tests"
cargo clippy --locked --quiet --all-targets -- -D warnings
cargo build --locked --quiet
run=target/debug/zattle-chain
head -n 113 ../fixtures/chain-recent.hex > "$tmp/start"
tail -n +114 ../fixtures/chain-recent.hex > "$tmp/next"
echo "Import: 16 mainnet headers after a trusted start of 113"
"$run" create "$tmp/journal" 3707751 "$tmp/start" > /dev/null
"$run" import "$tmp/journal" "$tmp/next" | tail -n 3
echo "Torn write: last 700 bytes cut off"
truncate -s -700 "$tmp/journal"
"$run" status "$tmp/journal"
echo "Replay: mainnet reorganization at 3710468, losing block first"
head -n 113 ../fixtures/reorg-3710468.hex > "$tmp/start"
tail -n +114 ../fixtures/reorg-3710468.hex > "$tmp/next"
"$run" create "$tmp/fork" 3710355 "$tmp/start" > /dev/null
"$run" import "$tmp/fork" "$tmp/next" | head -n 6
