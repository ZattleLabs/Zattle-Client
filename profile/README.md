![Zattle Labs — Independent Zcash research](https://github.com/ZattleLabs/Zattle-Client/raw/main/docs/zattle.svg)

[Research desk](https://zattle.vercel.app) · [Client](https://github.com/ZattleLabs/Zattle-Client) · [Verification](https://zattle.vercel.app/verification) · [Roadmap](https://zattle.vercel.app/roadmap)

## What we’re testing
 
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
