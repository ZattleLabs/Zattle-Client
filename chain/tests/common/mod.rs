#![allow(dead_code)]
pub const GENESIS: &str = "../fixtures/chain-genesis.hex";
pub const RECENT: &str = "../fixtures/chain-recent.hex";

pub fn chain(file: &str) -> Vec<Vec<u8>> {
    let text = std::fs::read_to_string(file).unwrap();
    text.lines()
        .map(|l| {
            (0..l.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&l[i..i + 2], 16).unwrap())
                .collect()
        })
        .collect()
}
/// SplitMix64. Fixed seeds keep every run identical.
pub struct Rng(pub u64);
impl Rng {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        (z ^ (z >> 31)) % n
    }
}
