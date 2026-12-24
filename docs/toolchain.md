# Native toolchain
Upstream revision 3237c1496bb7566637d2bacf51c67d8c984d4e56. See https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle and its docs/GUIDE.md and docs/THREAT_MODEL.md.

Use an isolated x86-64 Linux machine with AVX2, 32 GiB RAM, 10 GB free or more, gcc, rustup, Bash, GNU tools and Bazelisk as bazel. Allow four to six hours. Leave ../rattle unused. From the repository root run ./scripts/bootstrap.sh. The script checks prerequisites, pins a sibling checkout, installs the musl target and runs the upstream bootstrap and the external Bazel target. Re-run in a fresh directory to compare artifacts.

The host in verification/bootstrap.log fails the memory preflight. scripts/compiler.sh goes another way: it builds the same source on a hosted runner with less memory, and stops after stage 2, the first complete compiler. That compiler exists and has compiled our programs, see docs/rattle.md. The full bootstrap has not run, and there is no checked proof.

The external MODULE.bazel and client/BUILD.bazel are proposed integration files based on upstream tests/outside. The research preview is unmaintained, unaudited and has documented soundness gaps. The bootstrap, compiler frontend, model and host remain trust assumptions. No production use.
