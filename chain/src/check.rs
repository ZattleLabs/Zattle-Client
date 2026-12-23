//! Checks that need one header and nothing else.
use crate::header::Header;
use primitive_types::U256;
use sha2::{Digest, Sha256};

/// Block hash in wire order. Explorers print the bytes reversed.
pub type Hash = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    Layout,
    Version,
    Target,
    HashAboveTarget,
    Equihash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checked {
    pub hash: Hash,
    pub parent: Hash,
    pub work: U256,
    pub time: u32,
    pub bits: u32,
}

/// Mainnet limit: 2^243 - 1.
pub fn limit() -> U256 {
    (U256::one() << 243) - 1
}

pub fn hash(raw: &[u8]) -> Hash {
    Sha256::digest(Sha256::digest(raw)).into()
}

/// Expand the compact target. Rejects negative, zero, overflowing and too easy values.
pub fn target(bits: u32) -> Option<U256> {
    let (size, mantissa) = (bits >> 24, bits & 0x007f_ffff);
    if bits & 0x0080_0000 != 0 {
        return None;
    }
    let value = if size <= 3 {
        U256::from(mantissa >> (8 * (3 - size)))
    } else {
        let shift = 8 * (size - 3);
        let wide = U256::from(mantissa);
        if wide.bits() as u32 + shift > 256 {
            return None;
        }
        wide << shift
    };
    (!value.is_zero() && value <= limit()).then_some(value)
}

/// floor(2^256 / (target + 1)), written so that it cannot overflow.
pub fn work(target: U256) -> U256 {
    (!target / (target + 1)) + 1
}

/// Layout, version, target range, hash below target, Equihash(200, 9).
///
/// Whether `bits` is the value the difficulty rule demands needs ancestors, see [`crate::rules`].
pub fn check(raw: &[u8]) -> Result<Checked, Invalid> {
    let header = Header::parse(raw).ok_or(Invalid::Layout)?;
    // The top bit is a flag in later formats, so a signed reading must be at least 4.
    if (header.version as i32) < 4 {
        return Err(Invalid::Version);
    }
    let target = target(header.bits).ok_or(Invalid::Target)?;
    let hash = hash(raw);
    if U256::from_little_endian(&hash) > target {
        return Err(Invalid::HashAboveTarget);
    }
    equihash::is_valid_solution(200, 9, &raw[..108], &header.nonce, &header.solution)
        .map_err(|_| Invalid::Equihash)?;
    Ok(Checked {
        hash,
        parent: header.previous,
        work: work(target),
        time: header.time,
        bits: header.bits,
    })
}

/// Hash the way explorers print it.
pub fn display(hash: &Hash) -> String {
    hash.iter().rev().map(|b| format!("{b:02x}")).collect()
}
