//! The rules against recorded blocks, known addresses and arithmetic in 128 bits.
use gates_host::{block, bridge, bridge::Kind, bridge::{Deal, Offer}, launch, launch::Terms};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn any(&mut self) -> u64 {
        let shift = self.next() % 64;
        self.next() >> shift
    }
}

fn hash(text: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
}

#[test]
fn recorded_blocks_show_work_and_the_exact_reward() {
    let text = std::fs::read_to_string("../../fixtures/rewards.csv").unwrap();
    let mut count = 0;
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let (height, bits) = (f[0].parse().unwrap(), u32::from_str_radix(f[2], 16).unwrap());
        assert!(block::meets(&hash(f[1]), bits), "{height}");
        assert_eq!(block::reward(height, f[3].parse().unwrap()), Some(f[4].parse().unwrap()), "{height}");
        count += 1;
    }
    assert_eq!(count, 200);
}

#[test]
fn work_is_decided_at_the_exact_target() {
    let mut limit = [0u8; 32];
    limit[4..7].copy_from_slice(&[0x01, 0x21, 0xcb]);
    assert!(block::meets(&limit, 0x1c01_21cb));
    limit[31] = 1;
    assert!(!block::meets(&limit, 0x1c01_21cb));
    limit[6] = 0xca;
    assert!(block::meets(&limit, 0x1c01_21cb));
    // Negative, too small and too large sizes are never enough.
    for bits in [0x1c81_21cb, 0x0201_21cb, 0x2101_21cb, 0] {
        assert!(!block::meets(&[0; 32], bits));
    }
}

#[test]
fn rewards_stay_within_their_heights() {
    assert_eq!(block::reward(block::NU8 - 1, 0), None);
    assert_eq!(block::reward(block::NU8, 0), Some(41_666_668));
    assert_eq!(block::reward(block::HALVING, 0), None);
    assert_eq!(block::reward(block::NU8, u64::MAX), None);
    let mut r = Rng(1);
    for _ in 0..100_000 {
        let fees = r.any();
        assert_eq!(block::removed(fees) as u128, fees as u128 * 6 / 10);
    }
}

const T1: (&str, [u8; 4]) = ("t1PEp2GJLSdhDfCKqc2J211WKDUS1NfoQNy", [129, 85, 102, 102]);
const T3: (&str, [u8; 4]) = ("t3K4aLYagSSBySdrfAGGeUd5H9z5Qvz88t2", [64, 86, 100, 19]);
const TEX: &str = "tex1s2rt77ggv6q989lr49rkgzmh5slsksa9khdgte";
// Made from 43 arbitrary bytes, only to test the checksum. It belongs to nobody.
const SAPLING: &str = "zs1r23clxd5mzfsh79vn6pg0kaytjeq8w4ur23clxd5mzfsh79vn6pg0kaytjeq8w4ur23cskxpxna";
const UNIFIED: &str = "u10j2s9sy4dmuakf57z58jc5t8yuswega82jpd2hk3q62l6fsphwyjxvmvfwy8skvvvea6dnkl8l9zpjf3m27qsav9y9nlj59hagmjf5xh0xxyqr8lymnmtjn6gzgrn04dr5s0k9k9wuxc2udzjh4llv47zm6jn6ff0j65s54h3m6p0n9ajswrqzpvy8eh4d5pvypyc6rp5m07uwmjp4sr0upca5hl7gr4pxg45m7vlnx5r7va4n6mfyr98twvjrhcyalwhddelnnjrkhcj0wcp5eyas2c2kcadrxyzw28vvv47q74";
const SOLANA: &str = "5tzFkiKscXHK5ZXCGbXZxdw7gTjjD1mBwuoFbhUvuAi9";

const P2PKH: (&str, [u8; 4]) = ("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", [0xc2, 0x9b, 0x7d, 0x93]);
const P2SH: (&str, [u8; 4]) = ("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy", [0x81, 0xfc, 0xfc, 0x02]);
const SEGWIT: &str = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
const TAPROOT: &str = "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0";
const EVM: &str = "0xd8dA6BF26964aF9D7eEd9e03E53415D37aA96045";

#[test]
fn addresses_are_recognised() {
    for (text, sum, kind) in [
        (T1.0, T1.1, Kind::Transparent),
        (T3.0, T3.1, Kind::Transparent),
        (T1.0, [0; 4], Kind::Unknown),
        (TEX, [0; 4], Kind::Exchange),
        (SAPLING, [0; 4], Kind::Sapling),
        (UNIFIED, [0; 4], Kind::Unified),
        (SOLANA, [0; 4], Kind::Solana),
        ("11111111111111111111111111111111", [0; 4], Kind::Unknown),
        (P2PKH.0, P2PKH.1, Kind::Bitcoin),
        (P2SH.0, P2SH.1, Kind::Bitcoin),
        (P2PKH.0, [0; 4], Kind::Unknown),
        (SEGWIT, [0; 4], Kind::Bitcoin),
        (TAPROOT, [0; 4], Kind::Bitcoin),
        (EVM, [0; 4], Kind::Ethereum),
        (&EVM[..41], [0; 4], Kind::Unknown),
        ("0xd8dA6BF26964aF9D7eEd9e03E53415D37aA9604g", [0; 4], Kind::Unknown),
        ("0x0000000000000000000000000000000000000000", [0; 4], Kind::Unknown),
        ("", [0; 4], Kind::Unknown),
        ("u1", [0; 4], Kind::Unknown),
    ] {
        assert_eq!(bridge::kind(text.as_bytes(), sum), kind, "{text}");
    }
}

#[test]
fn a_single_typo_is_noticed() {
    for text in [TEX, SAPLING, UNIFIED, SEGWIT, TAPROOT] {
        for at in 0..text.len() {
            for c in b"qpzry9x8gf2tvdw0s3jn54khce6mua7l1bio" {
                let mut b = text.as_bytes().to_vec();
                if b[at] == *c { continue }
                b[at] = *c;
                assert_eq!(bridge::kind(&b, [0; 4]), Kind::Unknown);
            }
        }
    }
}

#[test]
fn no_text_makes_the_rules_panic() {
    let mut r = Rng(2);
    for _ in 0..200_000 {
        let length = (r.next() % 120) as usize;
        let letters = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz0lIO\xff\x00";
        let any: Vec<u8> = (0..length).map(|_| letters[(r.next() % letters.len() as u64) as usize]).collect();
        let _ = bridge::kind(&any, [0; 4]);
    }
}

#[test]
fn only_fair_offers_pass() {
    // Offers as 1Click gave them on 2026-12-24: half a ZEC for SOL, and one SOL for ZEC.
    let zec = Offer { asked: 50_000_000, amount: 50_000_000, out: 6_227_350_248, least: 6_165_076_745, paid: 371_995_000, got: 371_648_262 };
    let sol = Offer { asked: 1_000_000_000, amount: 1_000_000_000, out: 7_911_902, least: 7_832_782, paid: 59_680_000, got: 58_863_759 };
    assert_eq!(bridge::deal(zec), Deal::Fair);
    assert_eq!(bridge::deal(sol), Deal::Fair);
    assert_eq!(bridge::deal(Offer { amount: 50_000_001, ..zec }), Deal::Amount);
    assert_eq!(bridge::deal(Offer { asked: 0, amount: 0, ..zec }), Deal::Amount);
    assert_eq!(bridge::deal(Offer { least: 6_100_000_000, ..zec }), Deal::Least);
    assert_eq!(bridge::deal(Offer { got: 350_000_000, ..zec }), Deal::Cost);
    assert_eq!(bridge::deal(Offer { got: 400_000_000, ..zec }), Deal::Fair);
    let mut r = Rng(3);
    for _ in 0..200_000 {
        let o = Offer { asked: r.any(), amount: r.any(), out: r.any(), least: r.any(), paid: r.any(), got: r.any() };
        let o = Offer { amount: o.asked, ..o };
        if bridge::deal(o) == Deal::Fair {
            assert!(o.least as u128 * 100 + 200 >= o.out as u128 * 99);
            assert!(o.got as u128 * 100 >= o.paid as u128 * 97);
        }
    }
}

#[test]
fn accepted_terms_keep_every_unit() {
    let good = Terms { burn: 5000, reserve: 4000, maker: 1000, lock: launch::LEAST_LOCK };
    assert_eq!(launch::check(good), launch::Answer::Accepted);
    assert_eq!(launch::check(Terms { reserve: 4001, ..good }), launch::Answer::Sum);
    assert_eq!(launch::check(Terms { burn: u64::MAX, ..good }), launch::Answer::Sum);
    assert_eq!(launch::check(Terms { burn: 1999, reserve: 7001, ..good }), launch::Answer::Burn);
    assert_eq!(launch::check(Terms { reserve: 2999, maker: 2001, ..good }), launch::Answer::Maker);
    assert_eq!(launch::check(Terms { lock: launch::LEAST_LOCK - 1, ..good }), launch::Answer::Lock);
    let mut r = Rng(4);
    for _ in 0..200_000 {
        let maker = r.next() % 2001;
        let burn = 2000 + r.next() % (8001 - maker);
        let terms = Terms { burn, reserve: 10_000 - burn - maker, maker, lock: launch::LEAST_LOCK };
        let fees = r.any();
        let (a, b, c) = launch::divide(fees, terms).unwrap();
        assert_eq!(a as u128 + b as u128 + c as u128, fees as u128);
        assert!(a as u128 >= fees as u128 * burn as u128 / 10_000);
        assert!(c as u128 <= fees as u128 * maker as u128 / 10_000);
    }
    assert!(launch::locked(100, 199, 100) && !launch::locked(100, 200, 100) && launch::locked(100, 99, 100));
}
