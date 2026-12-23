mod common;
use common::{chain, GENESIS, RECENT};
use primitive_types::U256;
use std::collections::HashMap;
use std::path::PathBuf;
use zattle_chain::check::{check, display, Hash, Invalid};
use zattle_chain::rules::Broken;
use zattle_chain::walk::{Error, Walk};

const NOW: u64 = 1_800_000_000;

fn none() -> HashMap<u32, Hash> {
    HashMap::new()
}
fn refs(raw: &[Vec<u8>]) -> Vec<&[u8]> {
    raw.iter().map(Vec::as_slice).collect()
}
fn file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("zattle-walk-{name}-{}", std::process::id()))
}

#[test]
fn walks_from_genesis_and_goes_on_after_a_restart() {
    let raw = chain(GENESIS);
    let path = file("restart");
    let mut whole = Walk::start(&raw[0]).unwrap();
    assert!(matches!(
        whole.extend(&refs(&raw[1..]), &none(), NOW),
        (10, None)
    ));
    let mut parts = Walk::start(&raw[0]).unwrap();
    for h in &raw[1..] {
        parts.save(&path).unwrap();
        parts = Walk::load(&path).unwrap();
        assert!(matches!(parts.extend(&[h], &none(), NOW), (1, None)));
    }
    std::fs::remove_file(&path).unwrap();
    let work = raw
        .iter()
        .fold(U256::zero(), |sum, h| sum + check(h).unwrap().work);
    for w in [&whole, &parts] {
        assert_eq!((w.height(), w.work()), (10, work));
        assert_eq!(*w.hash(), check(&raw[10]).unwrap().hash);
    }
}
#[test]
fn stops_at_the_first_bad_header_and_keeps_the_good_ones() {
    let raw = chain(GENESIS);
    let from = |headers: &[&[u8]], known: &HashMap<u32, Hash>, now| {
        let mut w = Walk::start(&raw[0]).unwrap();
        let (n, e) = w.extend(headers, known, now);
        assert_eq!(w.height() as usize, n);
        (n, e)
    };
    let mut bad = raw[4].clone();
    bad[1000] ^= 1;
    let (n, e) = from(&[&raw[1], &raw[2], &raw[3], &bad, &raw[5]], &none(), NOW);
    assert!(
        n == 3
            && matches!(
                e,
                Some(Error::Invalid(Invalid::HashAboveTarget | Invalid::Equihash))
            )
    );
    let (n, e) = from(&[&raw[1], &raw[3]], &none(), NOW);
    assert!(n == 1 && matches!(e, Some(Error::Gap)));
    let early = u32::from_le_bytes(raw[2][100..104].try_into().unwrap()) as u64 - 7201;
    let (n, e) = from(&refs(&raw[1..]), &none(), early);
    assert!(n == 1 && matches!(e, Some(Error::TooNew)));
    // Block 5 is known to be another one.
    let known = HashMap::from([(3, check(&raw[3]).unwrap().hash), (5, [7; 32])]);
    let (n, e) = from(&refs(&raw[1..]), &known, NOW);
    assert!(n == 4 && matches!(e, Some(Error::Checkpoint)));
}
#[test]
fn only_mainnet_genesis_starts_a_walk() {
    for raw in [&chain(GENESIS)[1], &chain(RECENT)[0]] {
        assert!(matches!(Walk::start(raw), Err(Error::NotGenesis)));
    }
}
#[test]
fn a_changed_state_is_refused() {
    let raw = chain(GENESIS);
    let path = file("changed");
    let mut w = Walk::start(&raw[0]).unwrap();
    w.extend(&refs(&raw[1..4]), &none(), NOW);
    w.save(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    for at in (0..bytes.len()).step_by(13) {
        let mut bad = bytes.clone();
        bad[at] ^= 4;
        std::fs::write(&path, bad).unwrap();
        assert!(
            matches!(Walk::load(&path), Err(Error::Corrupt)),
            "byte {at}"
        );
    }
    for cut in [0, 31, 44, 1487, bytes.len() - 1] {
        std::fs::write(&path, &bytes[..cut]).unwrap();
        assert!(matches!(Walk::load(&path), Err(Error::Corrupt)));
    }
    std::fs::remove_file(&path).unwrap();
}
/// The full window after NU7, with real headers. The state is written by hand, because nobody
/// walks 3.7 million blocks inside a unit test.
#[test]
fn a_state_after_nu7_goes_on() {
    use sha2::{Digest, Sha256};
    let raw = chain(RECENT);
    let write = |height: u32| {
        let path = file(&format!("nu7-{height}"));
        let mut bytes = b"ZATWLK01".to_vec();
        bytes.extend(height.to_le_bytes());
        bytes.extend(U256::from(5).to_little_endian());
        bytes.extend(raw[..113].concat());
        bytes.extend(Sha256::digest(&bytes));
        std::fs::write(&path, bytes).unwrap();
        let w = Walk::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        w
    };
    let mut w = write(3_707_863);
    assert!(matches!(
        w.extend(&refs(&raw[113..]), &none(), NOW),
        (16, None)
    ));
    assert_eq!(w.height(), 3_707_879);
    assert_eq!(
        display(w.hash()),
        "000000000128de71ee8e7806274b9ae8caea158b78f7152cd47037b6e7c3ace0"
    );
    // The same headers at a height with other rules do not fit.
    let (n, e) = write(3_000_000).extend(&refs(&raw[113..]), &none(), NOW);
    assert!(n == 0 && matches!(e, Some(Error::Broken(Broken::Difficulty { .. }))));
}
