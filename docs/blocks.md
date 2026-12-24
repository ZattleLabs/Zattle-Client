# M3 · Transactions that belong to a header
A checked header says nothing about the block behind it until the transactions are compared with it. After each header run, headers/bodies.py asks the same nodes for the complete new blocks and hands them to a separate program, blocks/.

## What is compared
- The block carries exactly the header that chain/ checked
- The Merkle root over all transaction IDs equals the one in the header
- No transaction appears twice. A repeated last transaction can leave the Merkle root unchanged (CVE-2012-2459)
- The coinbase names the right height
- Every transaction is made for the network upgrade of that height
- No bytes are missing or left over
- The block commitment in the header fits. It covers every byte of the block, signatures and proofs included

Parsing, transaction IDs, the Merkle tree and all commitment hashes come from zebra-chain 20.0.0. No cryptography is written here. blocks/ is apart from chain/, because the library brings many dependencies and needs a newer Rust.

## What this does not show
**No transaction is validated.** Whether a signature or proof is correct, whether amounts add up, double spends and scripts are not looked at. The comparison shows only that a block arrived exactly as its miner committed to it.

## Signatures and proofs
From transaction format 5 on, the ID leaves out signatures and proofs. A test in blocks/tests/bodies.rs records that the Merkle root misses such changes. The header covers these bytes through a second field, hashBlockCommitments (ZIP 221 and ZIP 244). It joins two hashes: one over the signatures and proofs of this block, one over the history of the current network upgrade up to its parent.

That history needs the roots of the Sapling, Orchard and Ironwood note commitment trees after every block. blocks/src/commitment.rs therefore carries a small state from block to block: the last height and hash, the tips of the three trees and the peaks of the history tree. It is about 5 KB.

**The state needs no trust.** It enters the hash that has to equal the header field, and the header has proof of work. A wrong state makes good blocks fail. To let a changed block pass, someone would have to find a hash collision. Tests change every byte of a recorded block and forge states, and each attempt is refused.

The history tree starts again with every network upgrade. headers/catchup.py began right before NU8 with trees from a public server (fixtures/nu8-start.json) and compared every block from 3,685,000 to the last committed header. The result is fixtures/nu8-record.json, which the scheduled job goes on from.

The activation block 3,685,000 itself is the one exception. Its field covers the history of the previous upgrade, which is not computed here, so its signatures and proofs were not compared. Before the next upgrade, the program needs a new zebra-chain and another catch-up run.

## Runs
The blocks come over the connections that already delivered headers, because nodes often refuse a second call. If those are not enough, further nodes are asked. A run takes the oldest missing blocks, at most 600. The others wait and are counted as `behind`. None is left out. blocks.json on the chain-data branch keeps the states after the last eight runs with new blocks. If a reorganization replaces the newest one, the run goes on from an older state. `covered` counts the blocks whose signatures and proofs were compared too. Many nodes silently stop after about 1 MB per request. A ping sent behind each request marks the end of the answer, and the rest is asked for again. A node that sends something unfitting is left, and the next one continues at the same block.

On 2026-12-24 the catch-up run compared 22,880 blocks with 58,733 transactions, 282 MB, in under five minutes (GitHub Actions run 51564172234, verification/signatures.log). In 22,879 of them the comparison included signatures and proofs.

Test with cd blocks, then cargo test --locked. verification/blocks.log has the output. Nine recorded blocks from Blockchair are in fixtures/blocks.
