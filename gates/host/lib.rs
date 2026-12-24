//! The rules for the tests, and as WebAssembly for the pages that run them.
#![allow(clippy::missing_safety_doc)]
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

pub mod block {
    include!(concat!(env!("OUT_DIR"), "/block.rs"));
}
pub mod bridge {
    include!(concat!(env!("OUT_DIR"), "/bridge.rs"));
}
pub mod launch {
    include!(concat!(env!("OUT_DIR"), "/launch.rs"));
}

/// The page writes a hash or an address here.
static TEXT: [AtomicU8; 512] = [const { AtomicU8::new(0) }; 512];
/// Up to three numbers of the last answer.
static OUT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn text(length: usize) -> ([u8; 512], usize) {
    let mut bytes = [0u8; 512];
    for (b, t) in bytes.iter_mut().zip(&TEXT) {
        *b = t.load(Relaxed);
    }
    (bytes, length.min(512))
}

#[unsafe(no_mangle)]
pub extern "C" fn input() -> *const AtomicU8 {
    TEXT.as_ptr()
}
#[unsafe(no_mangle)]
pub extern "C" fn out() -> *const AtomicU64 {
    OUT.as_ptr()
}
#[unsafe(no_mangle)]
pub extern "C" fn meets(bits: u32) -> u32 {
    let (bytes, _) = text(0);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&bytes[..32]);
    block::meets(&hash, bits) as u32
}
/// 1 with the reward and the fees that leave circulation, 0 if the rule does not cover the height.
#[unsafe(no_mangle)]
pub extern "C" fn reward(height: u32, fees: u64) -> u32 {
    let Some(reward) = block::reward(height, fees) else { return 0 };
    OUT[0].store(reward, Relaxed);
    OUT[1].store(block::removed(fees), Relaxed);
    1
}
/// Puts the bytes of a base58 text in its place and returns how many, 0 if it is none.
#[unsafe(no_mangle)]
pub extern "C" fn base58(length: usize) -> usize {
    let (t, n) = text(length);
    let Some((bytes, count)) = bridge::base58(&t[..n]) else { return 0 };
    for (t, b) in TEXT.iter().zip(bytes) {
        t.store(b, Relaxed);
    }
    count
}
/// The checksum comes as one number, its first byte the highest.
#[unsafe(no_mangle)]
pub extern "C" fn kind(length: usize, sum: u32) -> u32 {
    let (t, n) = text(length);
    bridge::kind(&t[..n], sum.to_be_bytes()) as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn deal(asked: u64, amount: u64, out: u64, least: u64, paid: u64, got: u64) -> u32 {
    bridge::deal(bridge::Offer { asked, amount, out, least, paid, got }) as u32
}
/// The answer to the terms. If they are accepted, the three parts of the fees as well.
#[unsafe(no_mangle)]
pub extern "C" fn launch(fees: u64, burn: u64, reserve: u64, maker: u64, lock: u32) -> u32 {
    let terms = launch::Terms { burn, reserve, maker, lock };
    if let Some((a, b, c)) = launch::divide(fees, terms) {
        OUT[0].store(a, Relaxed);
        OUT[1].store(b, Relaxed);
        OUT[2].store(c, Relaxed);
    }
    launch::check(terms) as u32
}
