//! Real mainnet headers. Expected hashes come from Zebra's vectors and Blockchair, not from us.
mod common;
use common::{chain, GENESIS, RECENT};
use primitive_types::U256;
use zattle_chain::check::{check, display, target, work, Invalid};

#[test]
fn known_hashes() {
    let show = |raw: &[u8]| display(&check(raw).unwrap().hash);
    assert_eq!(
        show(&chain(GENESIS)[0]),
        "00040fe8ec8471911baa1db1266ea15dd06b4a8a5c453883c000b031973dce08"
    );
    // The two records of the M0 fixture, recorded there before this code existed.
    let recorded = std::fs::read_to_string("../fixtures/blocks.json").unwrap();
    for raw in &chain(RECENT)[114..116] {
        assert!(recorded.contains(&show(raw)));
    }
}
#[test]
fn both_windows_are_linked_by_hash() {
    for file in [GENESIS, RECENT] {
        let checked: Vec<_> = chain(file).iter().map(|raw| check(raw).unwrap()).collect();
        assert!(checked.windows(2).all(|p| p[1].parent == p[0].hash));
    }
}
#[test]
fn any_flipped_byte_is_rejected() {
    // Version, parent, root, commitment, time, bits, nonce, length, solution: all 1,487 bytes.
    let raw = chain(RECENT)[5].clone();
    for i in 0..raw.len() {
        let mut bad = raw.clone();
        bad[i] ^= 1;
        assert!(check(&bad).is_err(), "byte {i}");
    }
}
#[test]
fn equihash_is_really_checked() {
    // Lower the difficulty to the limit, so only the solution can fail.
    let mut bad = chain(GENESIS)[1].clone();
    bad[104..108].copy_from_slice(&0x1f07ffffu32.to_le_bytes());
    let real = [bad[108], bad[109]];
    let mut seen = false;
    for n in 0..=u16::MAX {
        if n.to_le_bytes() == real {
            continue; // The one nonce this solution was mined for.
        }
        bad[108..110].copy_from_slice(&n.to_le_bytes());
        match check(&bad) {
            Err(Invalid::HashAboveTarget) => {}
            other => {
                assert_eq!(other, Err(Invalid::Equihash));
                seen = true;
                break;
            }
        }
    }
    assert!(seen);
}
#[test]
fn compact_targets() {
    assert_eq!(target(0x1f07ffff), Some(U256::from(0x07ffffu64) << 224));
    assert_eq!(target(0x03123456), Some(U256::from(0x123456)));
    assert_eq!(target(0x02123456), Some(U256::from(0x1234)));
    for bad in [
        0,
        0x1f080000,
        0x20001000,
        0x1c812f9a,
        0x01001234,
        0xff123456,
        0x22000001,
        0x23000001,
        u32::MAX,
    ] {
        assert_eq!(target(bad), None, "{bad:#x}");
    }
}
#[test]
fn work_is_the_expected_number_of_hashes() {
    assert_eq!(work(target(0x1f07ffff).unwrap()), U256::from(8192));
    for t in [U256::one(), U256::from(12345), (U256::one() << 200) + 77] {
        // w = floor(2^256 / (t + 1)), so w * (t + 1) <= 2^256 < (w + 1) * (t + 1).
        let (w, d) = (work(t).full_mul(U256::one()), t + 1);
        let low = work(t).full_mul(d);
        let two256 = U256::MAX.full_mul(U256::one()) + 1;
        assert!(low <= two256 && low + d > two256 && !w.is_zero());
    }
}
#[test]
fn old_versions_are_rejected() {
    let mut raw = chain(GENESIS)[1].clone();
    raw[0] = 3;
    assert_eq!(check(&raw), Err(Invalid::Version));
}
