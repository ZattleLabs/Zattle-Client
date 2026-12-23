//! Mainnet rules that need ancestors: required difficulty and block time.
//! Zcash protocol specification 7.6 and 7.7.3, with the 25 second spacing from ZIP 218.
use crate::check::{limit, target};
use primitive_types::U256;

/// First heights with the shorter target spacings, from Zebra's mainnet constants.
pub const BLOSSOM: u32 = 653_600;
pub const NU7: u32 = 3_543_405;
const MEDIAN: usize = 11;
/// A block may be this many seconds ahead of the median time of its ancestors.
const AHEAD_OF_MEDIAN: i64 = 90 * 60;
/// And this many ahead of our own clock.
const AHEAD_OF_CLOCK: u64 = 2 * 60 * 60;

/// What the rules read from an ancestor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Past {
    pub time: u32,
    pub bits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broken {
    /// Too few ancestors to decide. Never treated as a pass.
    MissingContext,
    TimeTooEarly,
    TimeTooLate,
    Difficulty {
        expected: u32,
    },
}

/// Averaging window in blocks and target spacing in seconds.
fn parameters(height: u32) -> (usize, i64) {
    match height {
        NU7.. => (102, 25),
        BLOSSOM.. => (17, 75),
        _ => (17, 150),
    }
}

/// How many ancestors the rules for a block at `height` read.
pub fn depth(height: u32) -> usize {
    (parameters(height).0 + MEDIAN).min(height as usize)
}

fn median(past: &[Past]) -> i64 {
    let mut times: Vec<u32> = past.iter().take(MEDIAN).map(|p| p.time).collect();
    times.sort_unstable();
    times[times.len() / 2].into()
}

/// Inverse of [`target`], rounding down to 23 bits of mantissa.
fn compact(value: U256) -> u32 {
    let size = value.bits() as u32 / 8 + 1;
    let mantissa = if size <= 3 {
        value << (8 * (3 - size))
    } else {
        value >> (8 * (size - 3))
    };
    size << 24 | mantissa.low_u32()
}

/// `ThresholdBits(height)`. `past` holds at least [`depth`] ancestors, newest first.
pub fn expected_bits(height: u32, past: &[Past]) -> Option<u32> {
    let (window, spacing) = parameters(height);
    if height == 0 || past.len() < depth(height) {
        return None;
    }
    // Mainnet kept the limit while the window was not full. Applying the time adjustment to block 1
    // as well would give 0x1f06b851, which is not what the chain has.
    if height as usize <= window {
        return Some(compact(limit()));
    }
    // At most 102 targets below 2^243, so the sum fits.
    let mut sum = U256::zero();
    for p in &past[..window] {
        sum += target(p.bits)?;
    }
    let mean = sum / window;
    let span = window as i64 * spacing;
    let older = &past[window..depth(height)];
    // Integer division truncates toward zero, as the specification asks.
    let damped = span + (median(past) - median(older) - span) / 4;
    let bounded = damped.clamp(span * 84 / 100, span * 132 / 100);
    Some(compact((mean / span as u64 * bounded as u64).min(limit())))
}

/// Median time and difficulty for a block at `height` with these ancestors, newest first.
pub fn check(height: u32, block: Past, past: &[Past]) -> Result<(), Broken> {
    let expected = expected_bits(height, past).ok_or(Broken::MissingContext)?;
    let (time, median) = (i64::from(block.time), median(past));
    if time <= median {
        return Err(Broken::TimeTooEarly);
    }
    // Block 1 is exempt: it came almost nine hours after genesis.
    if height >= 2 && time > median + AHEAD_OF_MEDIAN {
        return Err(Broken::TimeTooLate);
    }
    if block.bits != expected {
        return Err(Broken::Difficulty { expected });
    }
    Ok(())
}

/// Too far ahead of `now` in Unix seconds. This is about our clock, not the block: the same
/// header can be fine later, so the answer is never stored.
pub fn too_new(time: u32, now: u64) -> bool {
    u64::from(time) > now.saturating_add(AHEAD_OF_CLOCK)
}
