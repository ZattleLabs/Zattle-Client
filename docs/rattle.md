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
scripts/compiler.sh built the Rattle compiler from upstream's pinned source on a hosted runner, up to stage 2, the first complete compiler. That took five hours and 22 minutes. scripts/native.sh then compiled our programs with it and ran them:

- The difficulty and time rules accept the same 2,030 recorded blocks as the test with stock Rust
- The height example prints the output that we expect
- The heartbeat rules give the expected answer in all 5,797 cases of fixtures/heartbeat.csv. scripts/heartbeat-cases.py works out these answers in Python and shares no code with the rules
- The rules for blocks, addresses, offers and launch terms in gates/ give the expected answer in all 15,626 cases of fixtures/gates.csv, 200 recorded mainnet blocks among them. scripts/gates-cases.py works out these answers in the same way

.github/workflows/native.yml repeats this with the finished compiler in a few minutes. The runs and the hashes of the files are in verification/rattle-native.log. Upstream's later stages, in which the compiler reproduces itself, were left out.

## What is proved
The heartbeat rules in heartbeat/src/rule.rt carry clauses, and the Rattle compiler has proved each of them for every possible input, not only for tested ones:

- burn never takes more than the vault holds, and takes exactly `left * (last + 1) / 1,000,000`, rounded down
- beat burns only for the very next block. What is left and what is burned add up to the same sum before and after. It can only stop with a panic if that sum does not fit into 64 bits
- split gives away exactly the fees, without a unit more or less
- share pays exactly `pot * held / total`, rounded down, and never more than the pot. It refuses exactly the inputs that make no sense

Three of the four also always end and never panic. The compiler found most of the proof by itself. heartbeat/proofs/ has the rest: what stays true in each round of the long division in share.

scripts/prove.sh proves the whole program that reads our cases, together with every library below it, and only then gets an executable. That executable gave the expected answer in all 5,797 cases. The script then breaks the rules in nine ways, and the compiler refuses every one. The output is in verification/heartbeat-proof.log.

What this does not say:

- **The browser runs another build.** The website has WebAssembly from stock Rust. It comes from the same source without the clauses, but no proof covers that compiler
- **It rests on Rattle.** We trust the proof checker AnTT, the front end of the compiler and our own build of it from pinned source. Upstream calls it an unmaintained research preview and lists known holes in rattle/docs/THREAT_MODEL.md
- **It is about these four functions.** Whether a block hash is real, who delivers it and what a Solana program would do with it is outside of the proof

## What is open
**The Zcash rules are not proved.** For the difficulty and time rules and for those in gates/, the compiler ran with --unproved. It translated the code, but showed no property of it. A statement like "no block with the wrong difficulty passes" needs a written contract.

The scheduled job still uses chain/. No block of the live network has been checked by the Rattle version.
