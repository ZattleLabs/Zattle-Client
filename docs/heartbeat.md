# Heartbeat burn
A design that lets Zcash blocks set the pace for $ZATTLE, a separate community token on Solana. **It is a concept.** There is no token, no Solana program, no reserve and no payout yet. The rules exist, and the website runs them with real Zcash blocks and test amounts.

## The loop
1. Trading fees are divided in half. One half buys ZEC for a reserve, the other buys back $ZATTLE for a vault
2. Every Zcash block burns a part of the vault. The last byte of its hash picks from 1 to 256 millionths
3. Holders who register a Zcash address get their part of a payout from the reserve

## What is in Rattle
heartbeat/src/rule.rt holds all three decisions, in Rattle's Rust dialect:

- `beat` lets each block count once and in order, and never burns more than the vault holds
- `split` divides fees without losing a unit
- `share` rounds each payout down, so that all payouts together never exceed the pot

## What was checked
scripts/heartbeat.sh removes the clauses and the line that names the dialect, and tests the same source with stock Rust 1.89, against exact arithmetic in 128 bits. The output is in verification/heartbeat.log.

The Rattle compiler has translated the same source as well. The program gave the expected answer in all 5,797 cases, which scripts/heartbeat-cases.py works out separately. See docs/rattle.md. The website still runs the version from stock Rust, because that one is WebAssembly.

**The rules are proved**, for every input: no block burns more than the vault holds, nothing appears or disappears, and no payout exceeds its pot. docs/rattle.md has the exact claims and what they rest on. The proof covers the program that Rattle builds, not the website's build from stock Rust, and it says nothing about the open points below.

## What is open
- A Solana program cannot see Zcash by itself. Someone has to deliver each block hash, and the design does not yet say who, or how the program checks it
- Zcash replaces its newest blocks now and then. A burn has to wait until enough blocks lie on top
- A miner could discard a block to get another hash. That costs the block reward, but it is possible
- The chain does not show who receives a shielded payout. Whoever runs the payout still knows the addresses
- Payouts to holders need legal review before anything launches
- An independent audit
