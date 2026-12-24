//! The rules against arithmetic in 128 bits, at the limits and in random cases.
use heartbeat_host::rule::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// Numbers of every size, not only large ones.
    fn any(&mut self) -> u64 {
        let shift = self.next() % 64;
        self.next() >> shift
    }
}

#[test]
fn burn_is_exact_for_every_byte() {
    let mut r = Rng(1);
    for last in 0..=255u8 {
        for left in [0, 1, 999_999, 1_000_000, u64::MAX].into_iter().chain((0..1000).map(|_| r.any())) {
            let exact = left as u128 * (last as u128 + 1) / PARTS as u128;
            assert_eq!(burn(left, last) as u128, exact);
        }
    }
}

#[test]
fn nothing_appears_or_disappears() {
    let mut r = Rng(2);
    for _ in 0..200 {
        let start = r.any();
        let mut vault = Vault { height: 7, left: start, burned: 0 };
        for height in 8..1008 {
            let Beat::Burned(next) = beat(vault, height, r.next() as u8) else { panic!() };
            assert!(next.left <= vault.left && next.height == height);
            assert_eq!(next.left as u128 + next.burned as u128, start as u128);
            vault = next;
        }
    }
}

#[test]
fn a_block_counts_once_and_in_order() {
    let vault = Vault { height: 100, left: 5_000_000, burned: 0 };
    assert_eq!(beat(vault, 100, 9), Beat::Repeated);
    assert_eq!(beat(vault, 0, 9), Beat::Repeated);
    assert_eq!(beat(vault, 102, 9), Beat::Skipped);
    assert_eq!(beat(vault, 101, 9), Beat::Burned(Vault { height: 101, left: 4_999_950, burned: 50 }));
    let end = Vault { height: u32::MAX, ..vault };
    assert_eq!(beat(end, u32::MAX, 9), Beat::Repeated);
}

#[test]
fn split_keeps_every_unit() {
    let mut r = Rng(3);
    for fees in [0, 1, 2, 3, u64::MAX].into_iter().chain((0..100_000).map(|_| r.any())) {
        let (reserve, vault) = split(fees);
        assert_eq!(reserve as u128 + vault as u128, fees as u128);
        assert!(vault - reserve <= 1);
    }
}

#[test]
fn share_is_exact() {
    let mut r = Rng(4);
    for _ in 0..200_000 {
        let (pot, total) = (r.any(), r.any() % MOST + 1);
        let held = r.any() % (total + 1);
        assert_eq!(share(pot, held, total).unwrap() as u128, pot as u128 * held as u128 / total as u128);
    }
    assert_eq!(share(u64::MAX, MOST, MOST), Some(u64::MAX));
    assert_eq!((share(5, 0, 0), share(5, 2, 1), share(5, 1, MOST + 1)), (None, None, None));
}

#[test]
fn payouts_never_exceed_the_pot() {
    let mut r = Rng(5);
    for _ in 0..2000 {
        let held: Vec<u64> = (0..r.next() % 50 + 1).map(|_| r.any() >> 10).collect();
        let (pot, total) = (r.any(), held.iter().sum::<u64>().max(1));
        let paid: u128 = held.iter().map(|&h| share(pot, h, total).unwrap() as u128).sum();
        assert!(paid <= pot as u128);
        // Rounding keeps back less than one unit for each holder.
        assert!(held.iter().all(|&h| h == 0) || pot as u128 - paid < held.len() as u128);
    }
}
