//! The Rust dialect is close to Rust. Without its first line and the clauses that Rattle proves,
//! stock Rust takes the same source.
use std::{env, fs, path::Path};

fn main() {
    let out = env::var("OUT_DIR").unwrap();
    for name in ["rule"] {
        let from = format!("../src/{name}.rt");
        println!("cargo::rerun-if-changed={from}");
        let text = fs::read_to_string(&from).unwrap();
        let body = text.strip_prefix("#![dialect(Rust)]\n").expect("not in the Rust dialect");
        // Each clause and each mark has a line of its own.
        let clauses = ["#[total]", "ensures ", "panics_only_if "];
        let body: String =
            body.split_inclusive('\n').filter(|line| !clauses.iter().any(|it| line.trim_start().starts_with(it))).collect();
        // An included file cannot start with inner documentation.
        fs::write(Path::new(&out).join(name.to_string() + ".rs"), body.replace("\n//!", "\n//")).unwrap();
    }
}
