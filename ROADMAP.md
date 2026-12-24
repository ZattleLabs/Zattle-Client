# Research gates
M0 Foundation — reproduce host checks, bootstrap the native compiler and archive evidence.
M1 Data structures — Rust header round trips tested. Native port and wider compatibility tests open.
M2 Network observer — scheduled public metadata checks, bounded backfill and a gap log tested. Headers from public Zcash nodes serve as a second source. All blocks since NU8 are compared with their headers, signatures and proofs included, but not validated. Native peer connectivity remains open.
M3 Chain state — header journal, fork choice, recovery, required difficulty and time rules tested as a Rust host experiment. Runs on live headers from public nodes. Headers from genesis to block 3,707,863 checked once. The difficulty and time rules also exist in Rattle, tested against recorded blocks with stock Rust and with the Rattle compiler, and not proved. Two recorded mainnet reorganizations of one block each replayed. Deeper ones and any proof open.
M4 Client integration — check against established protocol implementations.
M5 Independent client — independent replication, interoperability testing and external review.
