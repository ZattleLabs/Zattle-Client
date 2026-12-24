//! The Rust dialect is close to Rust. Without its first line, stock Rust takes the same source.
use std::{env, fs, path::Path};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    for name in ["block", "bridge", "launch"] {
        let from = format!("../src/{name}.rt");
        println!("cargo::rerun-if-changed={from}");
        let text = fs::read_to_string(&from).unwrap();
        let body = text.strip_prefix("#![dialect(Rust)]\n").expect("not in the Rust dialect");
        // An included file cannot start with inner documentation.
        fs::write(Path::new(&out).join(name.to_string() + ".rs"), body.replace("\n//!", "\n//")).unwrap();
    }
}
