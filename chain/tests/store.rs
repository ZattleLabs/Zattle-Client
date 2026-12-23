mod common;
use common::{chain, GENESIS, RECENT};
use std::path::PathBuf;
use zattle_chain::check::Invalid;
use zattle_chain::index::{Change, Refused};
use zattle_chain::store::{Error, Store};

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zattle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn file(&self) -> PathBuf {
        self.0.join("headers")
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// The recent mainnet window, written once.
fn journal(name: &str, count: usize) -> (Temp, Vec<u8>) {
    let t = Temp::new(name);
    let raw = chain(RECENT);
    let mut s = Store::create(&t.file(), &raw[0], 3_707_864).unwrap();
    for h in &raw[1..count] {
        assert_eq!(s.insert(h).unwrap().1, Change::Extended);
    }
    drop(s);
    let bytes = std::fs::read(t.file()).unwrap();
    (t, bytes)
}

#[test]
fn restart_keeps_the_tip() {
    for (file, height) in [(GENESIS, 0), (RECENT, 3_707_864)] {
        let t = Temp::new(&format!("restart-{height}"));
        let raw = chain(file);
        let mut s = Store::create(&t.file(), &raw[0], height).unwrap();
        for (n, h) in raw[1..].iter().enumerate() {
            if n % 4 == 3 {
                drop(s);
                s = Store::open(&t.file()).unwrap();
            }
            assert_eq!(s.insert(h).unwrap().1, Change::Extended);
        }
        let before = *s.index().best();
        drop(s);
        let s = Store::open(&t.file()).unwrap();
        assert_eq!((*s.index().best(), s.dropped), (before, 0));
        assert_eq!(before.height, height + raw.len() as u32 - 1);
    }
}
#[test]
fn a_cut_at_any_byte_of_the_last_append_recovers() {
    let (t, bytes) = journal("cut", 4);
    let end = bytes.len() - 1495;
    let last = chain(RECENT)[3].clone();
    for cut in end..bytes.len() {
        std::fs::write(t.file(), &bytes[..cut]).unwrap();
        let mut s = Store::open(&t.file()).unwrap();
        assert_eq!((s.index().len(), s.dropped), (3, (cut - end) as u64));
        // Writing goes on, and the file ends up identical.
        if cut % 100 == 0 {
            s.insert(&last).unwrap();
            drop(s);
            assert_eq!(std::fs::read(t.file()).unwrap(), bytes);
        }
    }
}
#[test]
fn a_garbled_last_record_is_dropped_but_older_damage_is_reported() {
    let (t, bytes) = journal("flip", 4);
    let last = bytes.len() - 1495;
    for at in (8..bytes.len()).step_by(37) {
        let mut bad = bytes.clone();
        bad[at] ^= 0x10;
        std::fs::write(t.file(), &bad).unwrap();
        match Store::open(&t.file()) {
            Ok(s) if at >= last => assert_eq!((s.index().len(), s.dropped), (3, 1495)),
            // Bytes 8 to 11 hold the anchor height, see the next test.
            Ok(_) => assert!(at < 12, "byte {at} went unnoticed"),
            Err(Error::Corrupt { .. }) => assert!((12..last).contains(&at)),
            Err(e) => panic!("byte {at}: {e}"),
        }
        if at < last {
            assert_eq!(
                std::fs::read(t.file()).unwrap(),
                bad,
                "never rewrite a damaged journal"
            );
        }
    }
}
#[test]
fn refuses_bad_input_and_stays_usable() {
    let (t, bytes) = journal("bad", 3);
    let raw = chain(RECENT);
    let mut s = Store::open(&t.file()).unwrap();
    assert!(matches!(
        s.insert(&raw[5]),
        Err(Error::Refused(Refused::UnknownParent))
    ));
    assert!(matches!(
        s.insert(&raw[3][..1486]),
        Err(Error::Invalid(Invalid::Layout))
    ));
    assert_eq!(s.insert(&raw[2]).unwrap().1, Change::Known);
    assert!(matches!(Store::open(&t.file()), Err(Error::Locked)));
    assert_eq!(std::fs::read(t.file()).unwrap(), bytes);
    assert_eq!(s.insert(&raw[3]).unwrap().1, Change::Extended);
    assert!(
        Store::create(&t.file(), &raw[0], 0).is_err(),
        "never overwrite"
    );
    std::fs::write(t.0.join("other"), b"not a journal").unwrap();
    assert!(matches!(
        Store::open(&t.0.join("other")),
        Err(Error::NotAJournal)
    ));
}
