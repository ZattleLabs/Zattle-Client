//! Two reorganizations that happened on mainnet on 2026-12-24, replayed from recorded headers.
//! Each file holds 113 ancestors, the losing header, then five of the winning branch.
mod common;
use common::chain;
use std::path::PathBuf;
use zattle_chain::check::{check, display, Invalid};
use zattle_chain::index::Change;
use zattle_chain::store::{Error, Store};

const START: usize = 113;
/// Later than every recorded header.
const NOW: u64 = 1_800_000_000;
/// Height of the fork, then the losing, the winning and the deciding hash as an explorer lists them.
const CASES: [(u32, [&str; 3]); 2] = [
    (
        3_710_468,
        [
            "0000000000f1e0558eb87c30e2db5133c77ce3dc0033891dfef265aa727db3f6",
            "0000000000a6813d9ad36cc169b7cf52714fee6775b45115dbacb8cbe2676671",
            "00000000010d0dfdf2544737bee7b1b3445e102393802ff87e32a9a3baf42654",
        ],
    ),
    (
        3_711_057,
        [
            "000000000096b0d1bf984437296a7fdf5e60bab65cb2bfffc87febb6e4e07098",
            "000000000088542b4b06d73a80898cfed35567ca9e884dafeeaf5d3d70f39acf",
            "000000000071c011fdeca606099450b6be46942a6f8da0175c45a37855911ef1",
        ],
    ),
];

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let file = std::env::temp_dir().join(format!("zattle-reorg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        Self(file)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
fn recorded(height: u32) -> Vec<Vec<u8>> {
    let raw = chain(&format!("../fixtures/reorg-{height}.hex"));
    assert_eq!(raw.len(), START + 6);
    raw
}
fn begin(name: &str, height: u32, raw: &[Vec<u8>]) -> (Temp, Store) {
    let t = Temp::new(&format!("{name}-{height}"));
    let s = Store::create(&t.0, &raw[..START], height - START as u32).unwrap();
    (t, s)
}

/// Both blocks are fully valid headers with the same parent and the same work.
#[test]
fn the_rivals_are_equal() {
    for (height, names) in CASES {
        let raw = recorded(height);
        let h: Vec<_> = raw[START..].iter().map(|r| check(r).unwrap()).collect();
        for (h, name) in h.iter().zip(names) {
            assert_eq!(display(&h.hash).to_string(), name);
        }
        assert_eq!((h[0].parent, h[0].work), (h[1].parent, h[1].work));
        assert_eq!(h[2].parent, h[1].hash);
    }
}
/// The node of the explorer saw the losing block first and had to switch.
#[test]
fn the_loser_first() {
    for (height, _) in CASES {
        let raw = recorded(height);
        let (t, mut s) = begin("loser", height, &raw);
        let (lost, change) = s.insert(&raw[START], NOW).unwrap();
        assert_eq!(change, Change::Extended);
        let (won, change) = s.insert(&raw[START + 1], NOW).unwrap();
        assert_eq!(change, Change::Side, "a tie keeps the block seen first");
        assert_eq!(s.index().best().hash, lost.hash);
        let (next, change) = s.insert(&raw[START + 2], NOW).unwrap();
        assert_eq!(
            change,
            Change::Reorg {
                undo: vec![lost.hash],
                apply: vec![won.hash, next.hash]
            }
        );
        for h in &raw[START + 3..] {
            assert_eq!(s.insert(h, NOW).unwrap().1, Change::Extended);
        }
        let tip = *s.index().best();
        assert_eq!(tip.height, height + 4);
        assert!(!s.index().best_chain().contains(&lost.hash));
        drop(s);
        let s = Store::open(&t.0).unwrap();
        assert_eq!(*s.index().best(), tip, "a restart ends on the same branch");
        assert!(s.index().get(&lost.hash).is_some());
    }
}
/// A node that saw the winner first never switches and ends in the same place.
#[test]
fn the_winner_first() {
    for (height, _) in CASES {
        let raw = recorded(height);
        let (_t, mut s) = begin("winner", height, &raw);
        let mut order = raw[START..].to_vec();
        order.swap(0, 1);
        let changes: Vec<_> = order.iter().map(|h| s.insert(h, NOW).unwrap().1).collect();
        assert_eq!(changes[1], Change::Side);
        assert!(changes
            .iter()
            .enumerate()
            .all(|(n, c)| n == 1 || *c == Change::Extended));
        assert_eq!(s.index().best().hash, check(&raw[START + 5]).unwrap().hash);
    }
}
/// The write of the deciding header is cut at various lengths. The old branch stays until the
/// header arrives again, and then the switch happens once.
#[test]
fn a_crash_during_the_switch() {
    for (height, _) in CASES {
        let raw = recorded(height);
        let (t, mut s) = begin("crash", height, &raw);
        let lost = s.insert(&raw[START], NOW).unwrap().0.hash;
        s.insert(&raw[START + 1], NOW).unwrap();
        let before = std::fs::metadata(&t.0).unwrap().len() as usize;
        s.insert(&raw[START + 2], NOW).unwrap();
        drop(s);
        let whole = std::fs::read(&t.0).unwrap();
        for cut in [before + 1, before + 700, whole.len() - 1] {
            std::fs::write(&t.0, &whole[..cut]).unwrap();
            let mut s = Store::open(&t.0).unwrap();
            assert_eq!(s.index().best().hash, lost);
            assert!(s.dropped > 0);
            let change = s.insert(&raw[START + 2], NOW).unwrap().1;
            assert!(
                matches!(change, Change::Reorg { undo, apply } if undo == [lost] && apply.len() == 2)
            );
            drop(s);
            assert_eq!(std::fs::read(&t.0).unwrap(), whole);
        }
    }
}
/// A changed deciding header cannot cause a switch.
#[test]
fn a_forged_header_does_not_switch() {
    let (height, _) = CASES[0];
    let raw = recorded(height);
    let (_t, mut s) = begin("forged", height, &raw);
    let lost = s.insert(&raw[START], NOW).unwrap().0.hash;
    s.insert(&raw[START + 1], NOW).unwrap();
    for byte in [36, 100, 143, 1486] {
        let mut h = raw[START + 2].clone();
        h[byte] ^= 1;
        let refused = s.insert(&h, NOW);
        assert!(
            matches!(refused, Err(Error::Invalid(Invalid::HashAboveTarget))),
            "{byte}"
        );
        assert_eq!(s.index().best().hash, lost);
    }
}
