//! zattle-blocks <file>
//!
//! The file repeats: height (u32 LE), block hash (32 bytes, wire order), length (u32 LE), block.
//! Prints one line per block: height, bytes, then version=count. Stops at the first refusal.
use std::{env, error::Error, fs, process::ExitCode};
use zattle_blocks::check;

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], &'static str> {
    let (head, tail) = rest.split_at_checked(n).ok_or("file ends early")?;
    *rest = tail;
    Ok(head)
}
fn run() -> Result<(), Box<dyn Error>> {
    let [_, path] = &env::args().collect::<Vec<_>>()[..] else {
        return Err("usage: zattle-blocks <file>".into());
    };
    let file = fs::read(path)?;
    let mut rest = &file[..];
    while !rest.is_empty() {
        let height = u32::from_le_bytes(take(&mut rest, 4)?.try_into()?);
        let hash = take(&mut rest, 32)?.try_into()?;
        let size = u32::from_le_bytes(take(&mut rest, 4)?.try_into()?);
        let body = check(height, hash, take(&mut rest, size as usize)?)
            .map_err(|e| format!("block {height}: {e:?}"))?;
        let versions: Vec<_> = body
            .versions
            .iter()
            .map(|(v, n)| format!("{v}={n}"))
            .collect();
        println!("{height} {} {}", body.bytes, versions.join(" "));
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
