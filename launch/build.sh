#!/bin/sh
# Builds the Rattle rules that the keeper runs. Needs rustup.
set -eu
cd "$(dirname "$0")/.."
mkdir -p launch/rules
sh scripts/heartbeat.sh launch/rules/heartbeat.wasm
sh scripts/gates.sh launch/rules/gates.wasm
