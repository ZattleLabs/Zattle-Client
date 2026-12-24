//! The rule from ../src/rule.rt against recorded mainnet blocks and against chain/src/rules.rs.
use difficulty_host::rule::{self, Answer, Block, Wide};
use std::collections::BTreeMap;
use zattle_chain::{check::target, rules};

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

fn recorded() -> BTreeMap<u32, Block> {
    let text = std::fs::read_to_string("../../../fixtures/difficulty.csv").unwrap();
    text.lines()
        .skip(1)
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            (f[0].parse().unwrap(), Block { time: f[1].parse().unwrap(), bits: u32::from_str_radix(f[2], 16).unwrap() })
        })
        .collect()
}

/// The Rust version's answer. It takes the ancestors newest first.
fn other(height: u32, block: Block, past: &[Block]) -> Answer {
    let past: Vec<_> = past.iter().rev().map(|b| rules::Past { time: b.time, bits: b.bits }).collect();
    match rules::check(height, rules::Past { time: block.time, bits: block.bits }, &past) {
        Ok(()) => Answer::Fits,
        Err(rules::Broken::MissingContext) => Answer::Undecided,
        Err(rules::Broken::TimeTooEarly) => Answer::TooEarly,
        Err(rules::Broken::TimeTooLate) => Answer::TooLate,
        Err(rules::Broken::Difficulty { expected }) => Answer::Difficulty(expected),
    }
}

fn hex(number: &Wide) -> String {
    number.iter().rev().map(|d| format!("{d:08x}")).collect()
}

#[test]
fn recorded_blocks_fit() {
    let all = recorded();
    let mut fits = 0;
    for (&h, &block) in all.iter().skip(1) {
        let Some(past) = (h - rule::depth(h) as u32..h).map(|h| all.get(&h).copied()).collect::<Option<Vec<_>>>() else {
            continue;
        };
        assert_eq!(rule::check(h, block, &past), Answer::Fits, "block {h}");
        for bit in 0..32 {
            let bits = block.bits ^ 1 << bit;
            assert_eq!(rule::check(h, Block { bits, ..block }, &past), Answer::Difficulty(block.bits));
        }
        fits += 1;
    }
    assert_eq!(fits, 2030);
}

#[test]
fn both_versions_read_targets_alike() {
    let mut r = Rng(3);
    let edges = [0, 1, 0x7f_ffff, 0x80_0000, 0xff_ffff, 0x7_ffff, 0x8_0000, 0xff, 0x100, 0xffff];
    let edges = (0..256u32).flat_map(|size| edges.map(|m| size << 24 | m));
    for bits in edges.chain((0..200_000).map(|_| r.below(1 << 32) as u32)) {
        let theirs = target(bits).map(|t| format!("{t:064x}"));
        assert_eq!(rule::target(bits).map(|t| hex(&t)), theirs, "{bits:#x}");
    }
}

#[test]
fn both_versions_agree_on_random_ancestors() {
    let mut r = Rng(11);
    let mut seen = [0; 5];
    for round in 0..200_000u32 {
        let near = [1, 2, 17, 18, 28, 29, 653_599, 653_600, 3_543_404, 3_543_405, u32::MAX];
        let h = near[r.below(11) as usize];
        // Half of the rounds have plausible times and targets, the others any.
        let wild = round % 2 == 1;
        let start = r.below(1 << 31) as u32;
        let bits = 0x1c00_0000 + r.below(0x7f_ffff) as u32;
        let mut make = |i: u32| Block {
            time: if wild { r.below(1 << 32) as u32 } else { start + 40 * i + r.below(200) as u32 },
            bits: if wild { ((r.below(30) + 2) << 24 | r.below(0x81_0000)) as u32 } else { bits + r.below(4) as u32 },
        };
        let count = rule::depth(h) as u32;
        let past: Vec<Block> = (0..count).map(&mut make).collect();
        let mut block = make(count + 3);
        if let Some(bits) = rule::expected(h, &past).filter(|_| round % 3 != 0) {
            block.bits = bits;
        }
        let answer = rule::check(h, block, &past);
        assert_eq!(answer, other(h, block, &past), "round {round}, height {h}");
        seen[match answer {
            Answer::Fits => 0,
            Answer::Undecided => 1,
            Answer::TooEarly => 2,
            Answer::TooLate => 3,
            Answer::Difficulty(_) => 4,
        }] += 1;
        if count > 0 {
            assert_eq!(rule::check(h, block, &past[1..]), Answer::Undecided);
        }
    }
    assert!(seen.iter().all(|&n| n > 1_000), "{seen:?}");
}

#[test]
fn the_page_gets_the_same_answers() {
    let all = recorded();
    let past = difficulty_host::past();
    for h in 3_707_700..3_707_800 {
        for (i, a) in (h - 113..h).enumerate() {
            // SAFETY: the buffer has room for 113 ancestors.
            unsafe {
                (*past.add(2 * i)).store(all[&a].time, std::sync::atomic::Ordering::Relaxed);
                (*past.add(2 * i + 1)).store(all[&a].bits, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let b = all[&h];
        assert_eq!(difficulty_host::answer(h, 113, b.time, b.bits), 0);
        assert_eq!(difficulty_host::answer(h, 113, b.time, b.bits ^ 1), 4 << 32 | u64::from(b.bits));
        assert_eq!(difficulty_host::answer(h, 113, b.time - 7200, b.bits), 2 << 32);
        assert_eq!(difficulty_host::answer(h, 113, b.time + 7200, b.bits), 3 << 32);
        assert_eq!(difficulty_host::answer(h, 112, b.time, b.bits), 1 << 32);
    }
}
