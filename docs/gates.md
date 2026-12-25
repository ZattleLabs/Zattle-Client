# Checks before money moves
Three sets of rules in Rattle, each behind one page of the website. They look at real Zcash blocks and real offers. The rules themselves move no money. The bridge shows prices without accepting deposits. Launches are open, and docs/launch.md says who moves what.

## Check a block
gates/src/block.rt decides whether a block hash shows enough work, and what its miner may take. Together with client/difficulty/src/rule.rt it answers four questions about any recent block: work, difficulty, time and reward.

Since the upgrade at block 3,543,405, 60 percent of all transaction fees leave circulation. The miner gets the other 40. The rule for the reward starts at block 3,685,000 and matches 200 recorded blocks to the last unit.

The page does not check the Equihash solution, the transactions or the header hash itself. Our hourly job checks solution and hash for every header, see docs/headers-live.md.

## Checked bridge
gates/src/bridge.rt recognises the addresses of Zcash, Bitcoin, Solana and of Ethereum with the chains that share its format: Base, Arbitrum and BNB Chain. It notices typos in Zcash and Bitcoin addresses. Solana addresses have no checksum. Ethereum addresses can carry one in their capital letters, which the rule does not check yet. The format also cannot tell Ethereum from Base, so the chain has to be compared by hand. For an offer it checks the amount, the guaranteed minimum and how much value is lost.

Offers come from the 1Click API of NEAR Intents. The addresses that visitors type stay in their browser: the offer is requested with public example addresses. **The rules do not make that service safe.** They only check what it tells us.

## Launch terms
gates/src/launch.rt holds the terms for coins that launch with the heartbeat of Zcash: at least 20 percent of the fees are burned, the maker gets at most 20 percent, and the maker's tokens stay locked for at least 103,680 Zcash blocks, about 30 days. Fees are divided without losing a unit. On the launchpad the maker gets no coins in advance, so the keeper passes the longest lock there is. See docs/launch.md for how a launch works and what is open.

## What was checked
scripts/gates.sh tests the sources with stock Rust 1.89 against recorded blocks, known addresses and exact arithmetic. The output is in verification/gates.log.

The Rattle compiler has translated the same sources as well. The program gave the expected answer in all 15,626 cases, which scripts/gates-cases.py works out separately. See docs/rattle.md. The website still runs the version from stock Rust, because that one is WebAssembly.

**Nothing is proved.** Tests and a compiler that accepts the code are no proof.

## What is open
- Swaps with real money need an independent review and a legal one
- A Solana program that keeps the launch terms, and an audit of it. Until then a keeper that we run does it, see docs/launch.md
- A safe way to bring Zcash block hashes to Solana
