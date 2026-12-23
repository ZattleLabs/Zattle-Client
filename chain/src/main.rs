//! zattle-chain create <journal> <height> <headers.hex>   trusted start, first header at height
//! zattle-chain import <journal> <headers.hex>            one header per line
//! zattle-chain status <journal>
//! zattle-chain walk <state> <headers> <checkpoints>        from genesis on, 1,487 raw bytes per header
//! zattle-chain tail <journal> <count>                      best chain, newest first: height hash time
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, error::Error, fs, path::Path, process::ExitCode};
use zattle_chain::{check::display, index::Change, store::Store, walk::Walk};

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

/// One "height hash" per line.
fn checkpoints(text: &str) -> Result<HashMap<u32, [u8; 32]>, Box<dyn Error>> {
    text.lines()
        .map(|line| {
            let (height, hash) = line.split_once(' ').ok_or("invalid checkpoint")?;
            let mut hash: [u8; 32] = hex(hash)?.try_into().map_err(|_| "invalid checkpoint")?;
            hash.reverse();
            Ok((height.parse()?, hash))
        })
        .collect()
}

fn status(store: &Store) {
    let (tip, anchor) = (store.index().best(), store.index().anchor());
    println!("trusted up to {} {}", anchor.height, display(&anchor.hash));
    println!("tip    {} {}", tip.height, display(&tip.hash));
    println!(
        "headers {}  work {:#x}, trusted start included",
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
                &fs::read_to_string(file)?
                    .lines()
                    .map(hex)
                    .collect::<Result<Vec<_>, _>>()?,
                height.parse()?,
            )?);
        }
        ["import", journal, file] => {
            let mut store = Store::open(Path::new(journal))?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
            for (n, line) in fs::read_to_string(file)?.lines().enumerate() {
                let (header, change) = store
                    .insert(&hex(line)?, now)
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
        ["tail", journal, count] => {
            let store = Store::open(Path::new(journal))?;
            for hash in store.index().best_chain().iter().take(count.parse()?) {
                let node = store.index().get(hash).ok_or("best chain is broken")?;
                println!("{} {} {}", node.height, display(hash), node.past.time);
            }
        }
        ["walk", state, file, known] => {
            let (path, bytes) = (Path::new(state), fs::read(file)?);
            if bytes.len() % 1487 != 0 {
                return Err("not a whole number of headers".into());
            }
            let mut headers: Vec<&[u8]> = bytes.chunks(1487).collect();
            let mut walk = if path.exists() {
                Walk::load(path)?
            } else if headers.is_empty() {
                return Err("a new walk begins with the genesis header".into());
            } else {
                Walk::start(headers.remove(0))?
            };
            let checkpoints = checkpoints(&fs::read_to_string(known)?)?;
            let first = walk.height() + 1;
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
            let (taken, stopped) = walk.extend(&headers, &checkpoints, now);
            walk.save(path)?;
            let met = checkpoints.keys().filter(|h| (first..=walk.height()).contains(h));
            println!(
                "height {} {} work {:#x} added {taken} checkpoints {}",
                walk.height(),
                display(walk.hash()),
                walk.work(),
                met.count()
            );
            if let Some(e) = stopped {
                return Err(format!("header {}: {e}", first as usize + taken).into());
            }
        }
        _ => return Err(
            "usage: create <journal> <height> <hex> | import <journal> <hex> | status <journal> | tail <journal> <count> | walk <state> <headers> <checkpoints>"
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
