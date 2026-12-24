# M3 · A mainnet rule in Rattle
client/difficulty/ decides in Rattle which difficulty and time a Zcash mainnet block has to have. It covers all three averaging rules since genesis, the median time and the limits around it. chain/ has the same rules in Rust.

## What is in Rattle
- src/rule.rt holds the rules and the few operations on 256 bit numbers that they need. It uses no library beyond Rattle's own
- src/main.rt reads recorded blocks from standard input and checks each one whose ancestors come before it

Both files are in Rattle's Rust dialect. It looks like Rust, and the Rattle compiler takes it without contracts.

## What was checked
scripts/rattle-host.sh removes the line that names the dialect and tests the same source with stock Rust 1.89:

- All 2,030 recorded mainnet blocks with enough ancestors fit. Any single changed bit in their difficulty is noticed
- The version in chain/ gives the same answer in 200,000 random cases, with plausible and with hostile ancestors
- Both versions read 202,560 compact targets alike, among them edge cases of every size

The two versions share no code. scripts/wasm.sh compiles the same source to WebAssembly, so that the website can run it. The output is in verification/rattle.log.

## What is open
**Nothing is proved.** The tests above say nothing about Rattle's guarantees, and the Rattle compiler has not translated this program yet. scripts/compiler.sh tries to build that compiler from upstream's source on a hosted runner, and scripts/native.sh would then compile and run our programs with it. Even that gives no proof. Memory safety comes from a full Rattle build, and a statement like "no block with the wrong difficulty passes" needs a written contract.

The scheduled job still uses chain/. No block of the live network has been checked by the Rattle version.
