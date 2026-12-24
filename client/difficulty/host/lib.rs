//! The rule for the tests, and as WebAssembly for the page that lets visitors try it.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub mod rule {
    include!(concat!(env!("OUT_DIR"), "/rule.rs"));
}
use rule::{Answer, Block, check};

/// Time and bits of up to 113 ancestors, the oldest first. The page writes them here.
static PAST: [AtomicU32; 226] = [const { AtomicU32::new(0) }; 226];

#[unsafe(no_mangle)]
pub extern "C" fn past() -> *const AtomicU32 {
    PAST.as_ptr()
}

/// The answer's number in the upper half, and the required bits in the lower half if they differ.
#[unsafe(no_mangle)]
pub extern "C" fn answer(height: u32, count: usize, time: u32, bits: u32) -> u64 {
    let past: Vec<Block> = PAST
        .chunks_exact(2)
        .take(count)
        .map(|b| Block { time: b[0].load(Relaxed), bits: b[1].load(Relaxed) })
        .collect();
    let (kind, bits) = match check(height, Block { time, bits }, &past) {
        Answer::Fits => (0, 0),
        Answer::Undecided => (1, 0),
        Answer::TooEarly => (2, 0),
        Answer::TooLate => (3, 0),
        Answer::Difficulty(bits) => (4, bits),
    };
    kind << 32 | u64::from(bits)
}
