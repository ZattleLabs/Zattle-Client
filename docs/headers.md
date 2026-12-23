# M1 · Mainnet header reference
The first 1,487 bytes of each public block are preserved as hex. Source vectors from Zebra:

- https://github.com/ZcashFoundation/zebra/blob/main/zebra-test/src/vectors/block-main-0-000-000.txt
- https://github.com/ZcashFoundation/zebra/blob/main/zebra-test/src/vectors/block-main-0-000-001.txt

Use head -c 2974 on each raw text vector. Height is the fixture label, not a header field.
Run ./scripts/check.sh from the repository root. See tests/header.rs for the expected field values and negative cases.

Byte ranges are half open. Integers are little endian. Version [0,4), previous hash [4,36), Merkle root [36,68), commitment [68,100), timestamp [100,104), compact target [104,108), nonce [108,140), CompactSize [140,143), opaque solution [143,1487).

This Rust reference accepts one exact layout. It does not check ancestry, proof of work, transactions, target validity or consensus. It has not been compiled or verified with Rattle.
