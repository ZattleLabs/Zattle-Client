# Research gates
M0 Foundation — reproduce host checks, bootstrap the native compiler and archive evidence.
M1 Data structures — Rust header round trips tested. Native port and wider compatibility tests open.
M2 Network observer — scheduled public metadata checks, bounded backfill and a gap log tested. Headers from public Zcash nodes serve as a second source. Transactions of new blocks are compared with their headers, not validated. Native peer connectivity remains open.
M3 Chain state — header journal, fork choice, recovery, required difficulty and time rules tested as a Rust host experiment. Runs on live headers from public nodes. Headers from genesis to block 3,707,863 checked once. A replayed real reorganization and a native port open.
M4 Client integration — check against established protocol implementations.
M5 Independent client — independent replication, interoperability testing and external review.
