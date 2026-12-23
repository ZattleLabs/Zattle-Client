//! Append-only journal. The index is rebuilt from it, so there is one source of truth.
//!
//! File: 8 byte magic, height of the first header and number of trusted headers (u32 LE each), an
//! 8 byte checksum over those, then records of 1,487 header bytes plus an 8 byte checksum over the
//! record position and the header. The trusted headers come first.
use crate::check::{check, Checked, Invalid};
use crate::index::{Change, Index, Refused};
use crate::rules::{depth, too_new, Broken};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"ZATHDR02";
const HEAD: usize = 24;
const HEADER: usize = 1487;
const RECORD: usize = HEADER + 8;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// Another process has the journal open.
    Locked,
    NotAJournal,
    /// Damage that an interrupted append cannot explain. Nothing is repaired.
    Corrupt {
        record: usize,
    },
    Invalid(Invalid),
    Refused(Refused),
    /// Wrong difficulty or block time for its place in the chain.
    Broken(Broken),
    /// More than two hours ahead of the clock passed in. May be accepted later.
    TooNew,
    /// The trusted start is too short to check the difficulty of the next header.
    ShortStart {
        need: usize,
    },
    /// An earlier write failed. Reopen the journal to continue.
    Poisoned,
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

pub struct Store {
    file: File,
    index: Index,
    records: usize,
    poisoned: bool,
    /// Bytes of an unfinished append dropped while opening.
    pub dropped: u64,
}

fn sum(record: usize, header: &[u8]) -> [u8; 8] {
    let digest = Sha256::new()
        .chain_update((record as u64).to_le_bytes())
        .chain_update(header)
        .finalize();
    digest[..8].try_into().expect("8 of 32 bytes")
}
fn tag(bytes: &[u8]) -> [u8; 8] {
    Sha256::digest(bytes)[..8]
        .try_into()
        .expect("8 of 32 bytes")
}
/// Add a header to the trusted start. Rules apply as soon as it has enough ancestors.
fn trust(index: &mut Option<Index>, h: &Checked, height: u32) -> Result<(), Error> {
    let Some(i) = index else {
        *index = Some(Index::new(h, height));
        return Ok(());
    };
    match i.judge(h) {
        Ok(()) | Err(Broken::MissingContext) => i.trust(h).map_err(Error::Refused),
        Err(e) => Err(Error::Broken(e)),
    }
}
/// The next header must be checkable, or it would slip in unjudged.
fn complete(index: Option<Index>, trusted: usize) -> Result<Index, Error> {
    let index = index.ok_or(Error::ShortStart { need: 1 })?;
    let need = depth(index.anchor().height.saturating_add(1));
    if trusted < need {
        return Err(Error::ShortStart { need });
    }
    Ok(index)
}
fn lock(file: &File) -> Result<(), Error> {
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => Error::Locked,
        std::fs::TryLockError::Error(e) => Error::Io(e),
    })
}

impl Store {
    /// Create a journal from trusted, consecutive headers, the first one at `height`.
    /// They are not proven to belong to mainnet, but every rule with enough ancestors is applied.
    /// Fails if the file exists.
    pub fn create(path: &Path, start: &[Vec<u8>], height: u32) -> Result<Self, Error> {
        let mut head = MAGIC.to_vec();
        head.extend(height.to_le_bytes());
        head.extend((start.len() as u32).to_le_bytes());
        head.extend(tag(&head));
        let mut bytes = head;
        let mut index = None;
        for (n, raw) in start.iter().enumerate() {
            trust(&mut index, &check(raw).map_err(Error::Invalid)?, height)?;
            bytes.extend(raw);
            bytes.extend(sum(n, raw));
        }
        let index = complete(index, start.len())?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)?;
        lock(&file)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        // The directory entry has to survive a power cut too.
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        File::open(dir)?.sync_all()?;
        Ok(Self {
            file,
            index,
            records: start.len(),
            poisoned: false,
            dropped: 0,
        })
    }

    /// Replay the journal. Every header is checked again: the disk is not trusted.
    /// Only the clock rule is left out, it was settled when the header arrived.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        lock(&file)?;
        let mut head = [0; HEAD];
        file.read_exact(&mut head).map_err(|_| Error::NotAJournal)?;
        if &head[..8] != MAGIC || head[16..] != tag(&head[..16]) {
            return Err(Error::NotAJournal);
        }
        let number = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().expect("4 bytes"));
        let (height, trusted) = (number(8), number(12) as usize);
        let body = file.metadata()?.len() - HEAD as u64;
        let (whole, tail) = ((body / RECORD as u64) as usize, body % RECORD as u64);
        if whole < trusted {
            return Err(Error::Corrupt { record: whole });
        }

        let mut index: Option<Index> = None;
        let mut record = [0; RECORD];
        let (mut records, mut dropped) = (0, tail);
        for n in 0..whole {
            file.read_exact(&mut record)?;
            let (raw, tag) = record.split_at(HEADER);
            if tag != sum(n, raw) {
                // Only the very last record can be a write that never finished.
                if n >= trusted && n + 1 == whole && tail == 0 {
                    dropped = RECORD as u64;
                    break;
                }
                return Err(Error::Corrupt { record: n });
            }
            let bad = |_| Error::Corrupt { record: n };
            let checked = check(raw).map_err(|_| Error::Corrupt { record: n })?;
            match &mut index {
                Some(i) if n >= trusted => {
                    i.judge(&checked)
                        .map_err(|_| Error::Corrupt { record: n })?;
                    if i.insert(&checked) == Ok(Change::Known) || i.get(&checked.hash).is_none() {
                        return Err(Error::Corrupt { record: n });
                    }
                }
                _ => trust(&mut index, &checked, height).map_err(bad)?,
            }
            records += 1;
        }
        let index = complete(index, trusted)?;
        let end = (HEAD + records * RECORD) as u64;
        if dropped > 0 {
            file.set_len(end)?;
            file.sync_all()?;
        }
        file.seek(SeekFrom::Start(end))?;
        Ok(Self {
            file,
            index,
            records,
            poisoned: false,
            dropped,
        })
    }

    pub fn index(&self) -> &Index {
        &self.index
    }

    /// Check, persist, then update memory. When this returns `Ok`, the header is on disk.
    /// `now` is the current Unix time in seconds.
    pub fn insert(&mut self, raw: &[u8], now: u64) -> Result<(Checked, Change), Error> {
        if self.poisoned {
            return Err(Error::Poisoned);
        }
        let checked = check(raw).map_err(Error::Invalid)?;
        let Some(node) = self.index.place(&checked).map_err(Error::Refused)? else {
            return Ok((checked, Change::Known));
        };
        self.index.judge(&checked).map_err(Error::Broken)?;
        if too_new(checked.time, now) {
            return Err(Error::TooNew);
        }
        let mut record = raw.to_vec();
        record.extend(sum(self.records, raw));
        self.poisoned = true;
        self.file.write_all(&record)?;
        self.file.sync_data()?;
        self.poisoned = false;
        self.records += 1;
        Ok((checked, self.index.commit(node)))
    }
}
