# Observation model
For unsigned 32-bit heights, follows(p,c) means c > 0 and c - 1 = p. This is adjacency only. It cannot establish ancestry. docs/chain-state.md does that with parent hashes. Time differences use seconds on the same UTC day in this example. Negative intervals return None. Equal timestamps yield zero. These are display rules, not consensus rules.

The fixture was taken from https://api.blockchair.com/zcash/blocks on 2026-12-23. 18:20:55 UTC and 18:20:56 UTC become 66055 and 66056 seconds after midnight. The example uses these constants, with no wire parser. Test cases compare the functions to checked arithmetic over 256 × 256 input pairs and selected u32 limits. These finite checks are not a proof.
