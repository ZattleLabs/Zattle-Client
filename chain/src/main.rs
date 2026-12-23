//! zattle-chain create <journal> <height> <header.hex>
//! zattle-chain import <journal> <headers.hex>      one header per line
//! zattle-chain status <journal>
use std::{env, error::Error, fs, path::Path, process::ExitCode};
use zattle_chain::{check::display, index::Change, store::Store};

fn hex(line: &str) -> Result<Vec<u8>, String> {
    let line = line.trim();
    if !line.is_ascii() || line.len() % 2 != 0 {
        return Err("invalid hex".into());
    }
    (0..line.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&line[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn status(store: &Store) {
    let (tip, anchor) = (store.index().best(), store.index().anchor());
    println!(
        "anchor {} {} (trusted, not validated further back)",
        anchor.height,
        display(&anchor.hash)
    );
    println!("tip    {} {}", tip.height, display(&tip.hash));
    println!(
        "headers {}  work since anchor {:#x}",
        store.index().len(),
        tip.work
    );
    if store.dropped > 0 {
        println!(
            "recovered: dropped {} bytes of an unfinished append",
            store.dropped
        );
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["create", journal, height, file] => {
            status(&Store::create(
                Path::new(journal),
                &hex(&fs::read_to_string(file)?)?,
                height.parse()?,
            )?);
        }
        ["import", journal, file] => {
            let mut store = Store::open(Path::new(journal))?;
            for (n, line) in fs::read_to_string(file)?.lines().enumerate() {
                let (header, change) = store
                    .insert(&hex(line)?)
                    .map_err(|e| format!("line {}: {e}", n + 1))?;
                let what = match change {
                    Change::Known => "known".into(),
                    Change::Extended => "extended".into(),
                    Change::Side => "side branch".into(),
                    Change::Reorg { undo, apply } => {
                        format!("reorg, undo {} apply {}", undo.len(), apply.len())
                    }
                };
                println!("{} {what}", display(&header.hash));
            }
            status(&store);
        }
        ["status", journal] => status(&Store::open(Path::new(journal))?),
        _ => return Err(
            "usage: create <journal> <height> <hex> | import <journal> <hex> | status <journal>"
                .into(),
        ),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
