//! zattle-blocks <file> [<state> <new state>]
//!
//! The file repeats: height (u32 LE), block hash (32 bytes, wire order), length (u32 LE), block.
//! Prints one line per block: height, bytes, what the header covers, then version=count. Stops at
//! the first refusal. "ids" stands for transaction IDs, "all" for signatures and proofs too. The
//! second form needs a state that ends right before the first block, and writes the one after the
//! last good block.
use std::{env, error::Error, fs, process::ExitCode};
use zattle_blocks::commitment::{Cover, State};
use zattle_blocks::{check, check_all};

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    let (head, tail) = rest.split_at_checked(n).ok_or("file ends early")?;
    *rest = tail;
    Ok(head)
}
fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = env::args().collect();
    let (path, state) = match &args[..] {
        [_, path] => (path, None),
        [_, path, old, new] => (path, Some((old, new))),
        _ => return Err("usage: zattle-blocks <file> [<state> <new state>]".into()),
    };
    let mut carried = match state {
        Some((old, _)) => Some(State::read(&fs::read_to_string(old)?).ok_or("unusable state")?),
        None => None,
    };
    let done = blocks(path, &mut carried);
    if let (Some((_, new)), Some(state)) = (state, carried) {
        fs::write(new, state.write())?;
    }
    done
}
fn blocks(path: &str, state: &mut Option<State>) -> Result<(), Box<dyn Error>> {
    let file = fs::read(path)?;
    let mut rest = &file[..];
    while !rest.is_empty() {
        let height = u32::from_le_bytes(take(&mut rest, 4)?.try_into()?);
        let hash = take(&mut rest, 32)?.try_into()?;
        let size = u32::from_le_bytes(take(&mut rest, 4)?.try_into()?);
        let raw = take(&mut rest, size as usize)?;
        let (body, cover) = match state {
            Some(state) => check_all(height, hash, raw, state),
            None => check(height, hash, raw).map(|body| (body, Cover::WithoutSignatures)),
        }
        .map_err(|e| format!("block {height}: {e:?}"))?;
        let cover = if cover == Cover::All { "all" } else { "ids" };
        let versions: Vec<_> = body
            .versions
            .iter()
            .map(|(v, n)| format!("{v}={n}"))
            .collect();
        println!("{height} {} {cover} {}", body.bytes, versions.join(" "));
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
