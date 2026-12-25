#!/bin/bash
# Proves the clauses in heartbeat/src/rule.rt, the program around them and all of the libraries below, with
# the compiler from scripts/compiler.sh. The verified program then answers our recorded cases.
# Last, this breaks the rules on purpose and expects each broken one to be refused.
#
# This says that the source meets its clauses. It trusts AnTT, this build of Rattle's compiler and its front
# end, as docs/rattle.md explains. It says nothing about the website's build from stock Rust.
set -euo pipefail
cd "$(dirname "$0")/.."
tree=$PWD/../rattle/rattle
install "$tree/build/stage2/rattle" "$tree/build/rattle"
sha256sum "$tree/build/rattle" | cut -d' ' -f1
bazel=${BAZEL:-bazel}
rule=heartbeat/src/rule.rt
sha256sum heartbeat/src/*.rt heartbeat/proofs/*.antt

start=$SECONDS
$bazel build --verbose_failures ${CACHE:+--disk_cache="$CACHE"} //heartbeat
echo "PROVED //heartbeat with every library below it, in $(((SECONDS - start) / 60)) min"
sha256sum bazel-bin/heartbeat/heartbeat
bazel-bin/heartbeat/heartbeat < fixtures/heartbeat.csv > /tmp/verified.out
diff -u fixtures/heartbeat.expected /tmp/verified.out
echo "The verified program gave $(wc -l < /tmp/verified.out) answers as expected"

kept=$(mktemp)
cp $rule "$kept"
trap 'cp "$kept" '$rule EXIT
refused=0
broken() { # WHAT FROM TO
  python3 - "$rule" "$2" "$3" <<'P'
import sys
path, old, new = sys.argv[1:]
text = open(path).read()
assert text.count(old) == 1, old
open(path, "w").write(text.replace(old, new))
P
  if said=$($bazel run ${CACHE:+--disk_cache="$CACHE"} //heartbeat:heartbeat.dev 2>&1); then
    echo "ACCEPTED although broken: $1"; exit 1
  fi
  # It has to fail for its proof, and not for a typing error or a missing tool.
  grep -q "has goals that its tactic doesn't prove" <<< "$said" || { echo "$said"; exit 1; }
  echo "refused: $1"
  refused=$((refused + 1))
  cp "$kept" $rule
}
broken "burn takes one part too many" "u64::from(last) + 1;" "u64::from(last) + 2;"
broken "burn multiplies before it divides" "left / PARTS * parts + left % PARTS * parts / PARTS" "left * parts / PARTS"
broken "beat counts a burn twice" "burned: vault.burned + amount" "burned: vault.burned + amount + amount"
broken "beat leaves the vault full" "left: vault.left - amount" "left: vault.left"
broken "beat accepts a gap" "height - vault.height > 1" "height - vault.height > 2"
broken "split loses a unit" "(reserve, fees - reserve)" "(reserve, reserve)"
broken "share starts one bit too low" "let mut bit = 64;" "let mut bit = 63;"
broken "share stops one step early" "while rest >= total" "while rest > total"
broken "share pays one unit more" "Some(due)
}" "Some(due + 1)
}"
echo "All $refused broken rules were refused"
