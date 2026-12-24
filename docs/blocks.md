# M3 · Transactions that belong to a header
A checked header says nothing about the block behind it until the transactions are compared with it. After each header run, headers/bodies.py asks the same nodes for the complete new blocks and hands them to a separate program, blocks/.

## What is compared
- The block carries exactly the header that chain/ checked
- The Merkle root over all transaction IDs equals the one in the header
- No transaction appears twice. A repeated last transaction can leave the Merkle root unchanged (CVE-2012-2459)
- The coinbase names the right height
- Every transaction is made for the network upgrade of that height
- No bytes are missing or left over

Parsing, transaction IDs and the Merkle tree come from zebra-chain 20.0.0. No cryptography is written here. blocks/ is apart from chain/, because the library brings many dependencies and needs a newer Rust.

## What this does not show
**No transaction is validated.** Signatures, proofs, amounts, double spends and scripts are not looked at.

From transaction format 5 on, the ID leaves out signatures and proofs. The header covers them through another field that depends on the history of the whole upgrade, and that field is not checked yet. A node could therefore change such bytes unnoticed. A test in blocks/tests/bodies.rs records this.

## Runs
The blocks come over the connections that already delivered headers, because nodes often refuse a second call. If those are not enough, further nodes are asked. A run takes all blocks since the last one, at most 250. After a longer pause the oldest are left out and counted as `skipped`. A block that a reorganization replaced is compared again. A node that sends something unfitting is left, and the next one continues at the same block. The first run took the 100 newest blocks.

The first trial on 2026-12-24 compared 100 blocks with 227 transactions of the formats 5, 6 and 7 (GitHub Actions run 51472710437).

Test with cd blocks, then cargo test --locked. verification/blocks.log has the output. Four recorded blocks from Blockchair are in fixtures/blocks.
