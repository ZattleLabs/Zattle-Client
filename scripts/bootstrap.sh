#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
rev=3237c1496bb7566637d2bacf51c67d8c984d4e56
uname -sm
awk '/MemTotal/ {print "Host memory:", $2, "KiB"; if ($2 < 31000000) {print "Stopped before bootstrap: upstream requests 32 GiB."; exit 1}}' /proc/meminfo
for tool in rustup bazel git gcc; do command -v "$tool"; done
if [ ! -d ../rattle ]; then git clone https://github.com/anthropics/rattle ../rattle; (cd ../rattle && git checkout --detach "$rev"); fi
test "$(git -C ../rattle rev-parse HEAD)" = "$rev"
(cd ../rattle/antt && rustup target add x86_64-unknown-linux-musl)
(cd ../rattle/rattle && ./bootstrap.sh)
bazel run //client:height > verification/native-output.txt
diff -u examples/expected.txt verification/native-output.txt
