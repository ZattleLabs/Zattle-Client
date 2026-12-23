//! The old part of the chain, checked once in a straight line from genesis.
//!
//! Blocks far below the tip no longer change, so there is nothing to choose between and no need
//! to keep every header. A walk remembers the newest [`KEEP`] headers and the total work. That is
//! all the rules for the next header read.
//!
//! State file: 8 byte magic, height (u32 LE), total work (32 bytes LE), the kept headers from old
//! to new, SHA-256 over everything before it. It is replaced as a whole.
use crate::check::{check, display, Checked, Hash, Invalid};
use crate::rules::{self, Broken, Past};
use primitive_types::U256;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"ZATWLK01";
const HEADER: usize = 1487;
/// Ancestors the difficulty rule reads today.
pub const KEEP: usize = 113;
/// Mainnet block 0, as explorers print it.
pub const GENESIS: &str = "00040fe8ec8471911baa1db1266ea15dd06b4a8a5c453883c000b031973dce08";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The state file is not one, or was changed.
    Corrupt,
    NotGenesis,
    Invalid(Invalid),
    /// Does not follow the last header.
    Gap,
    Broken(Broken),
    TooNew,
    /// Another block sits at a height with a known hash. Its rules may hold, it is still not the
    /// chain other software agreed on.
    Checkpoint,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

struct Kept {
    raw: Vec<u8>,
    past: Past,
}

pub struct Walk {
    height: u32,
    hash: Hash,
    work: U256,
    kept: VecDeque<Kept>,
}

fn kept(raw: &[u8], h: &Checked) -> Kept {
    let past = Past {
        time: h.time,
        bits: h.bits,
    };
    Kept {
        raw: raw.to_vec(),
        past,
    }
}

/// [`check`] for many headers on all cores. The order stays.
fn check_all(headers: &[&[u8]]) -> Vec<Result<Checked, Invalid>> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let share = headers.len().div_ceil(cores).max(1);
    std::thread::scope(|s| {
        let parts: Vec<_> = headers
            .chunks(share)
            .map(|part| s.spawn(move || part.iter().map(|raw| check(raw)).collect::<Vec<_>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("check does not panic"))
            .collect()
    })
}

impl Walk {
    pub fn start(genesis: &[u8]) -> Result<Self, Error> {
        let h = check(genesis).map_err(Error::Invalid)?;
        if display(&h.hash) != GENESIS {
            return Err(Error::NotGenesis);
        }
        Ok(Self {
            height: 0,
            hash: h.hash,
            work: h.work,
            kept: VecDeque::from([kept(genesis, &h)]),
        })
    }

    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn hash(&self) -> &Hash {
        &self.hash
    }
    /// Total work, genesis included.
    pub fn work(&self) -> U256 {
        self.work
    }

    /// Appends headers until the first one that breaks a rule. Returns how many were taken and
    /// why it stopped. `checkpoints` maps heights to known hashes, `now` is Unix time.
    pub fn extend(
        &mut self,
        headers: &[&[u8]],
        checkpoints: &HashMap<u32, Hash>,
        now: u64,
    ) -> (usize, Option<Error>) {
        for (n, (raw, checked)) in headers.iter().zip(check_all(headers)).enumerate() {
            if let Err(e) = self.step(raw, checked, checkpoints, now) {
                return (n, Some(e));
            }
        }
        (headers.len(), None)
    }

    fn step(
        &mut self,
        raw: &[u8],
        checked: Result<Checked, Invalid>,
        checkpoints: &HashMap<u32, Hash>,
        now: u64,
    ) -> Result<(), Error> {
        let h = checked.map_err(Error::Invalid)?;
        let height = self.height.checked_add(1).ok_or(Error::Gap)?;
        if h.parent != self.hash {
            return Err(Error::Gap);
        }
        let new = kept(raw, &h);
        let before: Vec<Past> = self.kept.iter().rev().map(|k| k.past).collect();
        rules::check(height, new.past, &before).map_err(Error::Broken)?;
        if rules::too_new(h.time, now) {
            return Err(Error::TooNew);
        }
        if checkpoints
            .get(&height)
            .is_some_and(|known| *known != h.hash)
        {
            return Err(Error::Checkpoint);
        }
        let work = self.work.checked_add(h.work).ok_or(Error::Gap)?;
        (self.height, self.hash, self.work) = (height, h.hash, work);
        self.kept.push_back(new);
        if self.kept.len() > KEEP {
            self.kept.pop_front();
        }
        Ok(())
    }

    /// Replaces the file in one step, so an interruption leaves the old or the new state.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(self.height.to_le_bytes());
        bytes.extend(self.work.to_little_endian());
        for k in &self.kept {
            bytes.extend(&k.raw);
        }
        bytes.extend(Sha256::digest(&bytes));
        let tmp = path.with_extension("tmp");
        let mut file = File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        File::open(dir)?.sync_all()?;
        Ok(())
    }

    /// Reads a state and checks the kept headers again. Everything older, and the total work, is
    /// taken from the file: it says what an earlier run of this program found.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let bytes = fs::read(path)?;
        let body = bytes.len().checked_sub(32).ok_or(Error::Corrupt)?;
        let (bytes, sum) = bytes.split_at(body);
        if bytes.len() < 44 || &bytes[..8] != MAGIC || Sha256::digest(bytes)[..] != *sum {
            return Err(Error::Corrupt);
        }
        let height = u32::from_le_bytes(bytes[8..12].try_into().expect("4 bytes"));
        let work = U256::from_little_endian(&bytes[12..44]);
        let raw: Vec<&[u8]> = bytes[44..].chunks(HEADER).collect();
        if raw.len() != KEEP.min(height as usize + 1) {
            return Err(Error::Corrupt);
        }
        let mut last: Option<Hash> = None;
        let mut list = VecDeque::with_capacity(KEEP + 1);
        for (raw, h) in raw.iter().zip(check_all(&raw)) {
            let h = h.map_err(|_| Error::Corrupt)?;
            if last.is_some_and(|l| l != h.parent) {
                return Err(Error::Corrupt);
            }
            last = Some(h.hash);
            list.push_back(kept(raw, &h));
        }
        Ok(Self {
            height,
            hash: last.ok_or(Error::Corrupt)?,
            work,
            kept: list,
        })
    }
}
