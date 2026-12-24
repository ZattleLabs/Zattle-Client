# M3 · Header chain state
A Rust host experiment in chain/. The program reads headers from files and has no network code. docs/headers-live.md describes the separate job that asks public nodes. It is not a node. It has not been compiled or verified with Rattle.

## Checked for every header
- Exact 1,487 byte layout, parsed by modules/header.rs
- Version at least 4
- Compact target: positive, no overflow, at most 2^243 - 1
- Block hash (double SHA-256) not above the target
- Equihash(200, 9) solution
- Parent is known
- Compact target equals the required one, see below
- Time is later than the median of the previous 11 blocks, and from block 2 on at most 90 minutes later
- Time is at most two hours ahead of the local clock. This check runs once, on arrival

SHA-256 comes from `sha2`, Equihash from `equihash`, 256 bit integers from `primitive-types`. All versions are locked. Zattle implements no cryptography.

## Required difficulty
chain/src/rules.rs follows ThresholdBits from the Zcash protocol specification, section 7.7.3. The mean target of the averaging window is scaled by the time that window took, damped by four and bounded to 84 and 132 percent. The window and spacing depend on the height:

| Mainnet height | Window | Spacing |
| --- | --- | --- |
| up to 653,599 | 17 blocks | 150 s |
| from 653,600, Blossom | 17 blocks | 75 s |
| from 3,543,405, NU7 | 102 blocks | 25 s |

A decision needs the window plus 11 more ancestors, so 113 today. The ancestors come from the header's own branch. If one is missing the header is refused, never waved through.

Blocks 1 to 17 always use the limit. Applying the time adjustment to block 1 would give 1f06b851, while the chain has 1f07ffff. The recorded blocks settled this.

## Trusted start
A journal begins with consecutive headers that are trusted as given: genesis alone, or enough headers to judge the next one. They still pass every rule they have the ancestors for. This part of the program cannot tell whether they belong to mainnet. For the committed start docs/history.md answers that. Nothing may fork off below the last trusted header. A journal that starts shortly before a future upgrade with a longer window would have to be created again.

## Fork choice
The branch with strictly more accumulated work wins. On a tie the branch seen first stays. A change of branch reports the blocks to undo and to apply, in order. Headers that fork more than 1,000 blocks below the best tip are refused. The number matches Zebra's MAX_BLOCK_REORG_HEIGHT. Refusing by distance from the current tip is our simplification, not Zebra's state model.

## Journal
One append-only file: magic, start height and number of trusted headers with a checksum, then one record per header with a checksum over its position and content. A header counts as accepted after the file was synced. Opening replays and checks everything again. An unfinished last record is dropped and reported. Any earlier damage stops with an error, and the file stays untouched. One process at a time holds the file lock. Journals from the first version (ZATHDR01) are not read.

## Evidence
Fixtures: chain-genesis.hex holds the headers of blocks 0 to 10 from Zebra's test vectors. chain-recent.hex holds blocks 3,707,751 to 3,707,879 from Blockchair's raw block endpoint, fetched on 2026-12-23. The first 113 serve as the trusted start.

difficulty.csv holds height, time and compact target of 2,200 mainnet blocks from Blockchair, in four stretches: the first 300 blocks, both sides of Blossom, both sides of NU7, and 500 recent ones. 170 of them only serve as context. For the other 2,030 the computed target and the time limits match. The times and targets of this file were not checked against block hashes.

Run ./scripts/chain.sh and compare with verification/chain.log.

Fork tests use synthetic trees without proof of work, because mining competing headers is not possible here. 300 random trees are compared with a slow reference model.

## Two real reorganizations
On 2026-12-24 two blocks competed at height 3,710,468 and two at 3,711,057. The public explorer ZecBlock lists both cases: its node saw the losing block first, by less than 0.2 seconds, and switched when the next block arrived. fixtures/reorg-*.hex holds 113 ancestors, the losing header and five headers of the winning branch. headers/stale.py asked public nodes for them the same day. Two nodes had to send the same bytes, and the hashes equal those in the explorer. Both nodes ran Zakura. The Zebra nodes we asked did not send the losing blocks.

chain/tests/reorg.rs replays both cases with proof of work, difficulty and time rules:
- The rivals have the same parent and the same work, and both are valid headers.
- With the loser first, the switch undoes one header and applies two.
- With the winner first, there is no switch, and the tip is the same.
- If the write of the deciding header is cut, the old branch stays until the header arrives again.
- A changed deciding header is refused and causes no switch.

Both reorganizations are one block deep. Deeper ones are only covered by the synthetic trees. The replay covers headers, not transactions. Finite tests are not a proof.

## Open
- Commitments, transactions, block bodies and every rule about them
- Network upgrade checks and checkpoints
- Testnet with its minimum difficulty rule, and Regtest
- Serving or relaying to peers, header formats after version 4
- Pruning: the index keeps every header in memory
- Comparison with a running Zebra node
