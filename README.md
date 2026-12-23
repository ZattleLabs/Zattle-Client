# Zattle · M0
Independent Zcash client research. No network node or wallet is provided. No affiliation with Anthropic, Electric Coin Company or the Zcash Foundation.

## Reproduce the portable experiment
On x86-64 Linux, install rustup and a C linker, then run

    rustup toolchain install 1.89.0 --profile minimal
    ./scripts/check.sh

The Rattle Rust dialect file is the only implementation. This host test removes its dialect attribute, compiles the remaining lines with rustc, compares the program output and runs the tests. No Rattle compiler, formal theorem or network synchronization is implied. See verification/rust.log.

## Native experiment
Read docs/toolchain.md before building. Run ./scripts/bootstrap.sh in a disposable, trusted environment. This untested target is separate from the host tests. Inspect the complete command output and proof obligations before reporting any verified property.

## Layout
client/src/main.rt contains the metadata experiment. tests/metadata.rs supplies executable checks. fixtures/blocks.json records two public Blockchair records. examples/expected.txt is the output oracle. modules/ defines boundaries. The companion website's observer does not call this code.
