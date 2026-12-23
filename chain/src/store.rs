//! Append-only journal. The index is rebuilt from it, so there is one source of truth.
//!
//! File: 8 byte magic, anchor height (u32 LE), then records of 1,487 header bytes plus an
//! 8 byte checksum over the record position and the header. Record 0 is the anchor.
use crate::check::{check, Checked, Invalid};
use crate::index::{Change, Index, Refused};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"ZATHDR01";
const HEAD: usize = 12;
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
fn lock(file: &File) -> Result<(), Error> {
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => Error::Locked,
        std::fs::TryLockError::Error(e) => Error::Io(e),
    })
}

impl Store {
    /// Create a journal that starts at a trusted header. Fails if the file exists.
    pub fn create(path: &Path, anchor: &[u8], height: u32) -> Result<Self, Error> {
        let checked = check(anchor).map_err(Error::Invalid)?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)?;
        lock(&file)?;
        let mut bytes = MAGIC.to_vec();
        bytes.extend(height.to_le_bytes());
        bytes.extend(anchor);
        bytes.extend(sum(0, anchor));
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
            index: Index::new(&checked, height),
            records: 1,
            poisoned: false,
            dropped: 0,
        })
    }

    /// Replay the journal. Every header is checked again: the disk is not trusted.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        lock(&file)?;
        let mut head = [0; HEAD];
        file.read_exact(&mut head).map_err(|_| Error::NotAJournal)?;
        if &head[..8] != MAGIC {
            return Err(Error::NotAJournal);
        }
        let height = u32::from_le_bytes(head[8..].try_into().expect("4 bytes"));
        let body = file.metadata()?.len() - HEAD as u64;
        let (whole, tail) = ((body / RECORD as u64) as usize, body % RECORD as u64);

        let mut index: Option<Index> = None;
        let mut record = [0; RECORD];
        let (mut records, mut dropped) = (0, tail);
        for n in 0..whole {
            file.read_exact(&mut record)?;
            let (raw, tag) = record.split_at(HEADER);
            if tag != sum(n, raw) {
                // Only the very last record can be a write that never finished.
                if n > 0 && n + 1 == whole && tail == 0 {
                    dropped = RECORD as u64;
                    break;
                }
                return Err(Error::Corrupt { record: n });
            }
            let checked = check(raw).map_err(|_| Error::Corrupt { record: n })?;
            match &mut index {
                None => index = Some(Index::new(&checked, height)),
                Some(i) => match i.insert(&checked) {
                    Ok(Change::Known) | Err(_) => return Err(Error::Corrupt { record: n }),
                    Ok(_) => {}
                },
            }
            records += 1;
        }
        let index = index.ok_or(Error::Corrupt { record: 0 })?;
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
    pub fn insert(&mut self, raw: &[u8]) -> Result<(Checked, Change), Error> {
        if self.poisoned {
            return Err(Error::Poisoned);
        }
        let checked = check(raw).map_err(Error::Invalid)?;
        let Some(node) = self.index.place(&checked).map_err(Error::Refused)? else {
            return Ok((checked, Change::Known));
        };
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
