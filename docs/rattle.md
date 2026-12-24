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

## Compiled by Rattle itself
scripts/compiler.sh built the Rattle compiler from upstream's pinned source on a hosted runner, up to stage 2, the first complete compiler. That took five hours and 22 minutes. scripts/native.sh then compiled two of our programs with it and ran them:

- The difficulty and time rules accept the same 2,030 recorded blocks as the test with stock Rust
- The height example prints the output that we expect

The run and the hashes of the files are in verification/rattle-native.log. The other Rattle sources in this repository have not been through this compiler. Upstream's later stages, in which the compiler reproduces itself, were left out.

## What is open
**Nothing is proved.** The compiler ran with --unproved: it accepts and translates the code, but shows no property of it. Memory safety comes from a full Rattle build, and a statement like "no block with the wrong difficulty passes" needs a written contract.

The scheduled job still uses chain/. No block of the live network has been checked by the Rattle version.
