mod common;
use common::{chain, GENESIS, RECENT};
use std::path::PathBuf;
use zattle_chain::check::Invalid;
use zattle_chain::index::{Change, Refused};
use zattle_chain::rules::Broken;
use zattle_chain::store::{Error, Store};

/// Headers 3,707,751 to 3,707,863 are the trusted start, 16 more follow.
const FIRST: u32 = 3_707_751;
const START: usize = 113;
const HEAD: usize = 24;
const RECORD: usize = 1495;
/// Later than every recorded header.
const NOW: u64 = 1_800_000_000;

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
/// The recent mainnet window with `count` headers after the trusted start.
fn journal(name: &str, count: usize) -> (Temp, Vec<u8>) {
    let t = Temp::new(name);
    let raw = chain(RECENT);
    let mut s = Store::create(&t.file(), &raw[..START], FIRST).unwrap();
    for h in &raw[START..START + count] {
        assert_eq!(s.insert(h, NOW).unwrap().1, Change::Extended);
    }
    drop(s);
    let bytes = std::fs::read(t.file()).unwrap();
    (t, bytes)
}

#[test]
fn restart_keeps_the_tip() {
    for (file, height, start) in [(GENESIS, 0, 1), (RECENT, FIRST, START)] {
        let t = Temp::new(&format!("restart-{height}"));
        let raw = chain(file);
        let mut s = Store::create(&t.file(), &raw[..start], height).unwrap();
        for (n, h) in raw[start..].iter().enumerate() {
            if n % 4 == 3 {
                drop(s);
                s = Store::open(&t.file()).unwrap();
            }
            assert_eq!(s.insert(h, NOW).unwrap().1, Change::Extended);
        }
        let before = *s.index().best();
        drop(s);
        let s = Store::open(&t.file()).unwrap();
        assert_eq!((*s.index().best(), s.dropped), (before, 0));
        assert_eq!(before.height, height + raw.len() as u32 - 1);
    }
}
#[test]
fn a_cut_in_the_last_append_recovers() {
    let (t, bytes) = journal("cut", 3);
    let end = bytes.len() - RECORD;
    let last = chain(RECENT)[START + 2].clone();
    // Opening replays 115 headers, so take every byte near the edges and samples in between.
    for cut in (end..bytes.len()).filter(|c| c - end < 12 || bytes.len() - c < 12 || c % 50 == 0) {
        std::fs::write(t.file(), &bytes[..cut]).unwrap();
        let mut s = Store::open(&t.file()).unwrap();
        assert_eq!(
            (s.index().len(), s.dropped),
            (START + 2, (cut - end) as u64)
        );
        // Writing goes on, and the file ends up identical.
        if cut % 100 == 0 {
            s.insert(&last, NOW).unwrap();
            drop(s);
            assert_eq!(std::fs::read(t.file()).unwrap(), bytes);
        }
    }
}
#[test]
fn a_garbled_last_record_is_dropped_but_older_damage_is_reported() {
    let (t, bytes) = journal("flip", 3);
    let last = bytes.len() - RECORD;
    for at in (0..HEAD)
        .chain((HEAD..bytes.len()).step_by(1409))
        .chain((last - 200..bytes.len()).step_by(37))
    {
        let mut bad = bytes.clone();
        bad[at] ^= 0x10;
        std::fs::write(t.file(), &bad).unwrap();
        match Store::open(&t.file()) {
            Ok(s) if at >= last => assert_eq!((s.index().len(), s.dropped), (START + 2, 1495)),
            Ok(_) => panic!("byte {at} went unnoticed"),
            Err(Error::NotAJournal) => assert!(at < HEAD),
            Err(Error::Corrupt { .. }) => assert!((HEAD..last).contains(&at)),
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
    let (t, bytes) = journal("bad", 2);
    let raw = chain(RECENT);
    let mut s = Store::open(&t.file()).unwrap();
    assert!(matches!(
        s.insert(&raw[START + 4], NOW),
        Err(Error::Refused(Refused::UnknownParent))
    ));
    assert!(matches!(
        s.insert(&raw[START + 2][..1486], NOW),
        Err(Error::Invalid(Invalid::Layout))
    ));
    assert_eq!(s.insert(&raw[START + 1], NOW).unwrap().1, Change::Known);
    assert!(matches!(Store::open(&t.file()), Err(Error::Locked)));
    assert_eq!(std::fs::read(t.file()).unwrap(), bytes);
    assert_eq!(s.insert(&raw[START + 2], NOW).unwrap().1, Change::Extended);
    assert!(
        Store::create(&t.file(), &raw[..START], FIRST).is_err(),
        "never overwrite"
    );
    std::fs::write(t.0.join("other"), b"not a journal").unwrap();
    assert!(matches!(
        Store::open(&t.0.join("other")),
        Err(Error::NotAJournal)
    ));
}
#[test]
fn a_short_or_broken_start_is_refused() {
    let t = Temp::new("start");
    let raw = chain(RECENT);
    let create = |start: &[Vec<u8>], height| Store::create(&t.file(), start, height).err();
    assert!(matches!(
        create(&raw[..START - 1], FIRST),
        Some(Error::ShortStart { need: 113 })
    ));
    assert!(matches!(
        create(&[], FIRST),
        Some(Error::ShortStart { need: 1 })
    ));
    let mut gap = raw[..START + 1].to_vec();
    gap.remove(50);
    assert!(matches!(
        create(&gap, FIRST),
        Some(Error::Refused(Refused::UnknownParent))
    ));
    assert!(!t.file().exists(), "a refused start leaves no file");
}
/// Real headers under a false height. Before NU7 the rule was another one, so they do not fit.
#[test]
fn difficulty_is_enforced_on_real_headers() {
    let t = Temp::new("height");
    let raw = chain(RECENT);
    assert!(matches!(
        Store::create(&t.file(), &raw[..START], 3_000_000).err(),
        Some(Error::Broken(Broken::Difficulty { .. }))
    ));
    let mut s = Store::create(&t.file(), &raw[..28], 3_000_000).unwrap();
    assert!(matches!(
        s.insert(&raw[28], NOW),
        Err(Error::Broken(Broken::Difficulty { .. }))
    ));
    assert_eq!(s.index().len(), 28);
}
#[test]
fn a_header_from_the_future_can_come_back_later() {
    let (t, bytes) = journal("clock", 1);
    let raw = chain(RECENT);
    let time = u32::from_le_bytes(raw[START + 1][100..104].try_into().unwrap()) as u64;
    let mut s = Store::open(&t.file()).unwrap();
    assert!(matches!(
        s.insert(&raw[START + 1], time - 7201),
        Err(Error::TooNew)
    ));
    assert_eq!(std::fs::read(t.file()).unwrap(), bytes);
    assert_eq!(
        s.insert(&raw[START + 1], time - 7200).unwrap().1,
        Change::Extended
    );
}
