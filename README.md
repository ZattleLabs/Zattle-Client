![Zattle Labs — Independent Zcash research](docs/zattle.svg)

[Research desk](https://zattle.vercel.app) · [Source](client/src/main.rt) · [Verification](https://zattle.vercel.app/verification) · [Roadmap](https://zattle.vercel.app/roadmap)

## What we’re testing

**M3 · Header chain state** — [Scope and open rules](docs/chain-state.md) · [Source](chain/src) · [Log](verification/chain.log). A Rust host experiment checks hash, target and Equihash of real mainnet headers, links them by parent hash, recomputes the required difficulty and time limits, follows forks and survives an interrupted write. A [scheduled job](docs/headers-live.md) asks public Zcash nodes for new headers and runs them through these checks. All headers before that, back to genesis, were [checked once](docs/history.md). The job also [compares the transactions of new blocks](docs/blocks.md) with their headers. It does not validate them. Transactions and network upgrades remain open. This is not a node.

**M2 · Public block observer** — [Sampling and recovery](docs/observer.md) · [Workflow runs](https://github.com/ZattleLabs/Zattle-Client/actions/workflows/observer.yml) · [Dashboard](https://zattle.vercel.app/network)
 
**M1 · Binary headers** — [Rust reference](https://github.com/ZattleLabs/Zattle-Client/blob/main/modules/header.rs) and [fixture notes](https://github.com/ZattleLabs/Zattle-Client/blob/main/docs/headers.md). Two mainnet headers round-trip byte for byte.

Zattle Labs explores how to specify and test the behavior of a Zcash client in Rattle. Our first experiment starts with two public block records. Are their heights consecutive? How much time separates their timestamps?

The [M0 experiment](https://github.com/ZattleLabs/Zattle-Client/blob/main/client/src/main.rt) checks these two properties. Two consecutive heights alone cannot establish that the blocks belong to the same chain. M3 answers that for the same two blocks: the header of 3,707,866 commits to the hash of 3,707,865.

| Research track | Current evidence |
| --- | --- |
| Public metadata | [Two recorded blocks](https://github.com/ZattleLabs/Zattle-Client/blob/main/fixtures/blocks.json) |
| Host tests | [Ten checks passed under Rust](https://github.com/ZattleLabs/Zattle-Client/blob/main/verification/rust.log) |
| Chain state tests | [Thirty-seven checks passed under Rust](verification/chain.log) |
| Header and block requests to nodes | [Thirty-one checks passed under Python](verification/headers.log) |
| Blocks against headers | [Eleven checks passed under Rust 1.91](verification/blocks.log) |
| Heartbeat burn rules, a concept | [Six checks passed under Rust](verification/heartbeat.log) |
| Rules for blocks, addresses, offers and launch terms | [Eight checks passed under Rust](verification/gates.log) |
| Native compiler | [Memory preflight stopped the build](https://github.com/ZattleLabs/Zattle-Client/blob/main/verification/bootstrap.log) |
| Formal verification | Four heartbeat rules proved in Rattle. No client properties proved |

[Reproduce the experiment](https://github.com/ZattleLabs/Zattle-Client#reproduce-the-portable-experiment) · [Explore public blocks](https://zattle.vercel.app/network)

Independent research. No affiliation with Anthropic, Electric Coin Company or the Zcash Foundation.

## Reproduce the portable experiment
On x86-64 Linux, install rustup and a C linker, then run

    rustup toolchain install 1.89.0 --profile minimal
    ./scripts/check.sh

The metadata experiment uses Rattle’s Rust dialect. The header parser is a separate Rust reference. This host test removes its dialect attribute, compiles the remaining lines with rustc, compares the program output and runs the tests. No Rattle compiler, formal theorem or network synchronization is implied. See verification/rust.log.

The chain state crate needs clippy and network access for its locked dependencies.

    rustup toolchain install 1.89.0 --profile minimal --component clippy
    ./scripts/chain.sh
    (cd blocks && cargo build --locked)
    python3 -m unittest discover -s headers

## Native experiment
Read docs/toolchain.md before building. Run ./scripts/bootstrap.sh in a disposable, trusted environment. This untested target is separate from the host tests. Inspect the complete command output and proof obligations before reporting any verified property.

## Layout
client/src/main.rt contains the metadata experiment. client/difficulty/ has the mainnet difficulty and time rules in Rattle, compiled with stock Rust and with the Rattle compiler, tested and not proved, see docs/rattle.md. tests/metadata.rs supplies executable checks. fixtures/blocks.json records two public Blockchair records. examples/expected.txt is the output oracle. modules/ defines boundaries. chain/ holds the M3 header chain state. headers/ asks public nodes for headers and blocks and feeds them to it. launch/ holds the keeper for [launches](docs/launch.md) on Solana, an experiment without an outside audit. gates/ holds the [rules](docs/gates.md) behind the block check, the bridge preview and the launch terms. heartbeat/ holds the rules of a [concept](docs/heartbeat.md) for the separate $ZATTLE token. blocks/ compares whole blocks with a header, signatures and proofs included. The companion website's observer does not call this code.
