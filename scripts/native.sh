#!/bin/bash
# Compiles our Rattle programs with the compiler from scripts/compiler.sh and runs them.
# --unproved: the compiler accepts and translates the code, but no property of it is proved.
set -euo pipefail
cd "$(dirname "$0")/.."
here=$PWD
cd ../rattle/rattle
source bootstrap/steps.sh
rattle=$PWD/build/stage2/rattle
sha256sum "$rattle"
build() { # NAME FOLDER
  rm -rf "zattle/$1" "build/zattle/$1"
  mkdir -p "zattle/$1" "build/zattle/$1"
  cp -r "$here/$2/src" "zattle/$1/src"
  printf 'deps = ["//library/std"],\n' > "zattle/$1/BUILD.bazel"
  compile "$rattle" "build/zattle/$1" "zattle/$1"
  link "$rattle" "build/zattle/$1" "$1"
  sha256sum "build/zattle/$1/$1"
}
build difficulty client/difficulty
build height client
build/zattle/height/height | tee /tmp/height.out
diff -u "$here/examples/expected.txt" /tmp/height.out
build/zattle/difficulty/difficulty < "$here/fixtures/difficulty.csv" | tee /tmp/difficulty.out
echo "2030 blocks fit, 170 only served as context" | diff -u - /tmp/difficulty.out
build heartbeat heartbeat
build/zattle/heartbeat/heartbeat < "$here/fixtures/heartbeat.csv" > /tmp/heartbeat.out
diff -u "$here/fixtures/heartbeat.expected" /tmp/heartbeat.out
echo "heartbeat: $(wc -l < /tmp/heartbeat.out) answers as expected"
build gates gates
build/zattle/gates/gates < "$here/fixtures/gates.csv" > /tmp/gates.out
diff -u "$here/fixtures/gates.expected" /tmp/gates.out
echo "gates: $(wc -l < /tmp/gates.out) answers as expected"
