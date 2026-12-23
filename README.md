![Zattle Labs — Independent Zcash research](docs/zattle.svg)

[Research desk](https://zattle.vercel.app) · [Source](client/src/main.rt) · [Verification](https://zattle.vercel.app/verification) · [Roadmap](https://zattle.vercel.app/roadmap)

## What we’re testing
 
**M2 · Public block observer** — [Sampling and recovery](docs/observer.md) · [Workflow runs](https://github.com/ZattleLabs/Zattle-Client/actions/workflows/observer.yml) · [Dashboard](https://zattle.vercel.app/network)
 
**M1 · Binary headers** — [Rust reference](https://github.com/ZattleLabs/Zattle-Client/blob/main/modules/header.rs) and [fixture notes](https://github.com/ZattleLabs/Zattle-Client/blob/main/docs/headers.md). Two mainnet headers round-trip byte for byte. Consensus validation remains open.

Zattle Labs explores how to specify and test the behavior of a Zcash client in Rattle. Our first experiment starts with two public block records. Are their heights consecutive? How much time separates their timestamps?

The [M0 experiment](https://github.com/ZattleLabs/Zattle-Client/blob/main/client/src/main.rt) checks these two properties. Two consecutive heights alone cannot establish that the blocks belong to the same chain.

| Research track | Current evidence |
| --- | --- |
| Public metadata | [Two recorded blocks](https://github.com/ZattleLabs/Zattle-Client/blob/main/fixtures/blocks.json) |
| Host tests | [Ten checks passed under Rust](https://github.com/ZattleLabs/Zattle-Client/blob/main/verification/rust.log) |
| Native compiler | [Memory preflight stopped the build](https://github.com/ZattleLabs/Zattle-Client/blob/main/verification/bootstrap.log) |
| Formal verification | No client properties proved |

[Reproduce the experiment](https://github.com/ZattleLabs/Zattle-Client#reproduce-the-portable-experiment) · [Explore public blocks](https://zattle.vercel.app/network)

Independent research. No affiliation with Anthropic, Electric Coin Company or the Zcash Foundation.

## Reproduce the portable experiment
On x86-64 Linux, install rustup and a C linker, then run

    rustup toolchain install 1.89.0 --profile minimal
    ./scripts/check.sh

The metadata experiment uses Rattle’s Rust dialect. The header parser is a separate Rust reference. This host test removes its dialect attribute, compiles the remaining lines with rustc, compares the program output and runs the tests. No Rattle compiler, formal theorem or network synchronization is implied. See verification/rust.log.

## Native experiment
Read docs/toolchain.md before building. Run ./scripts/bootstrap.sh in a disposable, trusted environment. This untested target is separate from the host tests. Inspect the complete command output and proof obligations before reporting any verified property.

## Layout
client/src/main.rt contains the metadata experiment. tests/metadata.rs supplies executable checks. fixtures/blocks.json records two public Blockchair records. examples/expected.txt is the output oracle. modules/ defines boundaries. The companion website's observer does not call this code.
