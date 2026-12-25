# Launch
How a coin starts on Solana with the heartbeat of Zcash. **Launches are open since 25 December 2026, and this is an experiment.** The curve exists on Solana mainnet since 25 December 2026, at `H8afEpsnjRruzWaHEqqGqES3nAfGHXtKgkdGZ2HTa6VQ`, and the keeper runs. Before that we tested everything on a local copy of mainnet. Nobody outside has audited it, so do not put in more than you can lose.

## What a visitor does
1. Names the coin and chooses its terms: how much of the trading fees feeds the burn, how much goes to the reserve, how much to them
2. Signs one transaction in their own wallet. The website never sees a key and never holds a coin
3. The coin trades at once

The terms are a memo in that first transaction, for example `zattle launch burn=5000 reserve=4000 maker=1000`, in hundredths of a percent. They can never be changed afterwards. gates/src/launch.rt decides whether terms are allowed.

## What Solana enforces
Coins launch on the Dynamic Bonding Curve of Meteora, a program that others wrote and run. launch/curve.mjs has the settings:

- 1,000,000,000 coins. Nobody can make more, and nobody can freeze an account
- The creator gets no coins in advance. Whoever wants some buys them like everyone else
- Every trade costs 1 percent, in SOL. Meteora keeps a fifth of that
- At 85 SOL trading moves to an open pool. Its liquidity is locked forever

## What the keeper does
Everything else is done by a program that we run, launch/keeper.mjs, with a wallet of its own. **No Solana program enforces this part, so holders have to trust us with it.** Its address is `8v4KHaHBj7KdFFenJorXGc2f9FYzivRpSAZDjgDNqTpt`. After each round of the header follower it goes through all coins:

1. It lets every final Zcash block since the last round have its turn. The last byte of the block hash decides how much of the vault burns, by `beat` in heartbeat/src/rule.rt
2. It collects the trading fees and divides them by the coin's terms, with `divide` in gates/src/launch.rt
3. It pays the reserve and the creator, and buys coins back with the rest. They wait in the vault for the next burns

Fees below 0.005 SOL wait. While nothing is bought, burns are settled together about every six hours, still block by block and in order.

Step 2 and 3 are one transaction, so they happen together or not at all. The only exception is the last money of a finished curve, where the keeper leaves a note of what it still owes and makes up for it in the next round.

## How to check it
Each transaction of the keeper carries a memo with its numbers, for example `zattle burn blocks=3713501-3713526 hash=... owed=0`. Anyone can take the vault before a burn and the hashes of these Zcash blocks, run the same rule and compare. Our own client follows the headers and checks their work, see docs/chain-state.md. A block counts once 100 others lie on top, because Zcash nodes never replace more than 99.

## What was tested
`npm test` in launch/ copies the real Meteora programs from mainnet into a local network and runs a whole life there: launch, trades, fees, burns, the move to the open pool and trades after it. It also breaks a round off halfway, forges a memo, hands over an old list of blocks and leaves a long gap. `beat` is proved in Rattle, `divide` is only tested. The keeper runs both as builds from stock Rust.

## What is open
- An independent audit
- The keeper is one wallet. If it stops, burns wait. If its key is stolen, unclaimed fees and the vaults are gone. A program on Solana would solve this
- GitHub starts the keeper about every ten minutes and is often late. No block is lost, burns only come later
- Buying back can be front-run. The keeper accepts at most 3 percent less than quoted
- The reserve holds SOL in a separate wallet. Buying ZEC and paying holders is not built, and it needs legal review first
- Name and image of a coin are files on our server, not on Solana

## What the keeper costs
We pay its transactions, about 0.00002 SOL each, and once per coin about 0.002 SOL for the account that holds the vault. If the wallet runs empty, burns and payments wait until it is filled again.

## How launches were opened
1. A new wallet for the keeper, used for nothing else, with about 0.1 SOL. A second address for the reserve
2. In the repository settings an environment `launch` that only `main` may use, with the secrets `KEEPER_KEY` and `SOLANA_RPC`. Nobody sends a key by chat or mail
3. The variables `LAUNCH_NETWORK=mainnet` and `LAUNCH_RESERVE`
4. The workflow "Launch keeper", started by hand with OPEN. It creates the curve and prints its address
5. The variable `LAUNCH_CONFIG` with that address, here and for the website. Removing it from the website closes launches again, while the keeper goes on for the coins that exist
