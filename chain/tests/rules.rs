//! Difficulty and time against 2,200 recorded mainnet blocks.
mod common;
use common::Rng;
use std::collections::BTreeMap;
use zattle_chain::rules::{check, depth, expected_bits, too_new, Broken, Past, BLOSSOM, NU7};

fn recorded() -> BTreeMap<u32, Past> {
    let text = std::fs::read_to_string("../fixtures/difficulty.csv").unwrap();
    text.lines()
        .skip(1)
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            let (time, bits) = (f[1].parse(), u32::from_str_radix(f[2], 16));
            let past = Past {
                time: time.unwrap(),
                bits: bits.unwrap(),
            };
            (f[0].parse().unwrap(), past)
        })
        .collect()
}
/// Ancestors of `height`, newest first, or None where the recording starts too late.
fn before(all: &BTreeMap<u32, Past>, height: u32) -> Option<Vec<Past>> {
    let first = height - depth(height) as u32;
    (first..height)
        .rev()
        .map(|h| all.get(&h).copied())
        .collect()
}

#[test]
fn every_recorded_block_has_the_expected_difficulty_and_time() {
    let all = recorded();
    let (mut old, mut blossom, mut nu7) = (0, 0, 0);
    for (&h, &block) in all.iter().skip(1) {
        let Some(past) = before(&all, h) else {
            continue;
        };
        assert_eq!(check(h, block, &past), Ok(()), "block {h}");
        match h {
            NU7.. => nu7 += 1,
            BLOSSOM.. => blossom += 1,
            _ => old += 1,
        }
    }
    // 170 blocks at the start of the four recordings only serve as context.
    assert_eq!((old, blossom, nu7), (471, 472, 1087));
}
#[test]
fn upgrades_change_the_rule_at_the_exact_height() {
    let all = recorded();
    for at in [BLOSSOM, NU7] {
        // The same ancestors, judged as if the upgrade came one block later.
        let past = before(&all, at).unwrap();
        assert_eq!(expected_bits(at, &past), Some(all[&at].bits));
        assert_ne!(expected_bits(at - 1, &past), Some(all[&at].bits));
    }
}
#[test]
fn any_other_difficulty_is_refused() {
    let all = recorded();
    for h in [2, 200, BLOSSOM + 40, NU7 + 300, 3_707_999] {
        let (block, past) = (all[&h], before(&all, h).unwrap());
        for bit in 0..32 {
            let bits = block.bits ^ 1 << bit;
            assert_eq!(
                check(h, Past { bits, ..block }, &past),
                Err(Broken::Difficulty {
                    expected: block.bits
                })
            );
        }
        // The cheapest allowed work.
        if h > 200 {
            let bits = 0x1f07_ffff;
            assert!(check(h, Past { bits, ..block }, &past).is_err());
        }
    }
}
#[test]
fn time_limits_are_exact() {
    let all = recorded();
    let h = 3_707_900;
    let (block, past) = (all[&h], before(&all, h).unwrap());
    let mut times: Vec<u32> = past[..11].iter().map(|p| p.time).collect();
    times.sort();
    let at = |time| check(h, Past { time, ..block }, &past);
    assert_eq!(at(times[5]), Err(Broken::TimeTooEarly));
    assert_eq!(at(times[5] + 1), Ok(()));
    assert_eq!(at(times[5] + 5400), Ok(()));
    assert_eq!(at(times[5] + 5401), Err(Broken::TimeTooLate));
    assert!(!too_new(10_000, 2_800));
    assert!(too_new(10_001, 2_800));
}
#[test]
fn missing_ancestors_never_pass() {
    let all = recorded();
    let h = 3_707_900;
    let past = before(&all, h).unwrap();
    assert_eq!(past.len(), 113);
    assert_eq!(check(h, all[&h], &past[..112]), Err(Broken::MissingContext));
    assert_eq!(check(0, all[&0], &[]), Err(Broken::MissingContext));
}
/// Hostile times and targets may give any answer except a panic or a target above the limit.
#[test]
fn random_context_stays_in_range() {
    let mut r = Rng(7);
    for _ in 0..20_000 {
        let h = [1, 17, 18, 27, BLOSSOM - 1, BLOSSOM, NU7 - 1, NU7, u32::MAX][r.below(9) as usize];
        let past: Vec<Past> = (0..depth(h))
            .map(|_| Past {
                time: r.below(1 << 32) as u32,
                bits: (((r.below(29) + 3) << 24) | (r.below(0x7_ffff) + 1)) as u32,
            })
            .collect();
        let bits = expected_bits(h, &past).unwrap();
        assert!(bits <= 0x1f07_ffff, "{bits:#x}");
    }
}
