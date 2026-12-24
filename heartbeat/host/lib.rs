//! The rules for the tests, and as WebAssembly for the page that lets visitors try them.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub mod rule {
    include!(concat!(env!("OUT_DIR"), "/rule.rs"));
}
use rule::{Beat, Vault};

/// Two numbers of the last answer. The page reads them here.
static OUT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn put(a: u64, b: u64) {
    OUT[0].store(a, Relaxed);
    OUT[1].store(b, Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn out() -> *const AtomicU64 {
    OUT.as_ptr()
}

/// 0 burned, 1 repeated, 2 skipped. After a burn: what is left, and all that has burned.
#[unsafe(no_mangle)]
pub extern "C" fn beat(before: u32, left: u64, burned: u64, height: u32, last: u32) -> u32 {
    match rule::beat(Vault { height: before, left, burned }, height, last as u8) {
        Beat::Burned(v) => {
            put(v.left, v.burned);
            0
        }
        Beat::Repeated => 1,
        Beat::Skipped => 2,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn split(fees: u64) {
    let (reserve, vault) = rule::split(fees);
    put(reserve, vault);
}

/// 1 with the holder's part, 0 if the numbers cannot be right.
#[unsafe(no_mangle)]
pub extern "C" fn share(pot: u64, held: u64, total: u64) -> u32 {
    rule::share(pot, held, total).map(|due| put(due, 0)).is_some() as u32
}
