# M3 · Header chain state
A Rust host experiment in chain/. It reads headers from files, never from peers, and it is not a node. It has not been compiled or verified with Rattle.

## Checked for every header
- Exact 1,487 byte layout, parsed by modules/header.rs
- Version at least 4
- Compact target: positive, no overflow, at most 2^243 - 1
- Block hash (double SHA-256) not above the target
- Equihash(200, 9) solution
- Parent is known. The anchor is the exception: it is trusted as given

SHA-256 comes from `sha2`, Equihash from `equihash`, 256 bit integers from `primitive-types`. All versions are locked. Zattle implements no cryptography.

## Fork choice
The branch with strictly more accumulated work wins. On a tie the branch seen first stays. A change of branch reports the blocks to undo and to apply, in order. Headers that fork more than 1,000 blocks below the best tip are refused. The number matches Zebra's MAX_BLOCK_REORG_HEIGHT. Refusing by distance from the current tip is our simplification, not Zebra's state model.

## Journal
One append-only file: magic, anchor height, then one record per header with a checksum over its position and content. A header counts as accepted after the file was synced. Opening replays and checks everything again. An unfinished last record is dropped and reported. Any earlier damage stops with an error, and the file stays untouched. The anchor height itself has no checksum. One process at a time holds the file lock.

## Evidence
Fixtures: chain-genesis.hex holds the headers of blocks 0 to 10 from Zebra's test vectors. chain-recent.hex holds blocks 3,707,864 to 3,707,879 from Blockchair's raw block endpoint, fetched on 2026-12-23. Run ./scripts/chain.sh and compare with verification/chain.log.

Fork tests use synthetic trees without proof of work, because mining competing headers is not possible here. 300 random trees are compared with a slow reference model. No real reorganization has been replayed. Finite tests are not a proof.

## Open
- Difficulty adjustment: whether `bits` is the required value. Without this rule an attacker can build a branch of cheap headers, but it still needs more total work to win
- Median time past and future time limits
- Commitments, transactions, block bodies and every rule about them
- Network upgrade checks and checkpoints
- Peers, other networks, header formats after version 4
- Pruning: the index keeps every header in memory
- Comparison with a running Zebra node
