#!/bin/bash
# Builds a Rattle compiler from the pinned upstream source, as far as we need it.
#
# Upstream's bootstrap.sh runs five stages. The later ones only make the compiler faster and check that
# it reproduces itself. This stops after stage 2, the first complete compiler, and goes on where an
# earlier run stopped. Upstream asks for 32 GiB. With less memory it runs fewer jobs at once.
#
# The result is ../rattle/rattle/build/stage2/rattle. No theorem covers it, as upstream says of its own.
set -euo pipefail
cd "$(dirname "$0")/.."
rev=3237c1496bb7566637d2bacf51c67d8c984d4e56
uname -sm; nproc; grep -E 'MemTotal|SwapTotal' /proc/meminfo
if [ ! -d ../rattle/.git ]; then
  mkdir -p ../rattle
  git -C ../rattle init -q
  git -C ../rattle fetch -q --depth=1 https://github.com/anthropics/rattle "$rev"
  git -C ../rattle checkout -q --detach FETCH_HEAD
fi
test "$(git -C ../rattle rev-parse HEAD)" = "$rev"
cd ../rattle/rattle
source bootstrap/steps.sh
mkdir -p build/stage{1,2}
export ANTT_CACHE_DIR=$PWD/build/stage1/antt-cache
say() { echo "$(date -u +%H:%M:%S) $*"; }

say "stage 0: antt"
(cd ../antt && rustup target add "$musl")
[ -x build/cargo/release/antt ] || build_antt
[ -e build/sources.done ] || { generate_sources; touch build/sources.done; }
bootstrap/mounts/generate.sh

say "stage 1: a first compiler, evaluated by antt"
[ -x build/stage1/bootstrap ] || compile_with_antt build/stage1/bootstrap
sha256sum build/stage1/bootstrap

say "stage 2: the whole compiler"
[ -e build/stage2.done ] || {
  compile_with_prover build/stage1/bootstrap build/stage2
  build_image
  link build/stage1/bootstrap build/stage2 rattle --image "$image"
  touch build/stage2.done
}
say "done"
sha256sum build/stage2/rattle
