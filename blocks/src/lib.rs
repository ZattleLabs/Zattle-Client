//! Does a block body belong to a header that chain/ has already checked?
//!
//! Parsing, transaction IDs and the Merkle tree come from zebra-chain. This crate only compares.
//! It does not decide whether a transaction is valid: no signatures, no proofs, no amounts, no
//! double spends.
pub mod commitment;

use commitment::{Cover, State};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use zebra_chain::block::{self, merkle, Block, Height};
use zebra_chain::parameters::Network;
use zebra_chain::serialization::ZcashDeserialize;
use zebra_chain::transaction;

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a block, or more bytes than one block.
    Malformed,
    /// Another header than the one asked for.
    OtherHeader,
    /// The coinbase names another height.
    OtherHeight,
    /// The transactions are not the ones the header commits to.
    MerkleRoot,
    /// A repeated transaction can leave the Merkle root unchanged (CVE-2012-2459).
    Duplicate,
    /// A transaction made for another network upgrade.
    OtherUpgrade,
    /// Does not follow the block the state ends with.
    NotNext,
    /// Signatures, proofs or the history are not the ones the header commits to.
    Commitment,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Body {
    pub bytes: usize,
    /// Number of transactions per format version.
    pub versions: BTreeMap<u32, usize>,
}
impl Body {
    pub fn transactions(&self) -> usize {
        self.versions.values().sum()
    }
}

/// `hash` in wire order, as chain/ reports it for `height`.
pub fn check(height: u32, hash: [u8; 32], raw: &[u8]) -> Result<Body, Refused> {
    parse(height, hash, raw).map(|(_, body)| body)
}

/// [`check`], and the commitment to signatures and proofs as well. Moves `state` one block on.
pub fn check_all(
    height: u32,
    hash: [u8; 32],
    raw: &[u8],
    state: &mut State,
) -> Result<(Body, Cover), Refused> {
    let (block, body) = parse(height, hash, raw)?;
    Ok((body, state.next(&Arc::new(block))?))
}

fn parse(height: u32, hash: [u8; 32], raw: &[u8]) -> Result<(Block, Body), Refused> {
    let mut rest = raw;
    let block = Block::zcash_deserialize(&mut rest).map_err(|_| Refused::Malformed)?;
    if !rest.is_empty() {
        return Err(Refused::Malformed);
    }
    if block.hash() != block::Hash(hash) {
        return Err(Refused::OtherHeader);
    }
    let ids: Vec<transaction::Hash> = block.transactions.iter().map(|t| t.hash()).collect();
    if ids.iter().copied().collect::<merkle::Root>() != block.header.merkle_root {
        return Err(Refused::MerkleRoot);
    }
    if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(Refused::Duplicate);
    }
    if block.coinbase_height() != Some(Height(height)) {
        return Err(Refused::OtherHeight);
    }
    block
        .check_transaction_network_upgrade_consistency(&Network::Mainnet)
        .map_err(|_| Refused::OtherUpgrade)?;
    let mut versions = BTreeMap::new();
    for t in &block.transactions {
        *versions.entry(t.version()).or_default() += 1;
    }
    let bytes = raw.len();
    Ok((block, Body { bytes, versions }))
}
