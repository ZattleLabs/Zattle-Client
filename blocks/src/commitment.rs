//! From transaction format 5 on, an ID leaves out signatures and proofs. The header covers them
//! through `hashBlockCommitments` (ZIP 244): a hash over the authorizing data of the block and
//! over the history of the network upgrade up to the block before (ZIP 221).
//!
//! All hashes come from zebra-chain. This module carries the state from block to block.
//!
//! The state needs no trust. A block passes only if state and signatures together give the hash in
//! a header that chain/ has checked. A wrong state can make a good block fail, never the reverse.
use crate::Refused;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use zebra_chain::block::{Block, ChainHistoryBlockTxAuthCommitmentHash, Commitment, Height};
use zebra_chain::history_tree::NonEmptyHistoryTree;
use zebra_chain::parallel::tree::NoteCommitmentTrees;
use zebra_chain::parameters::{Network, NetworkUpgrade};
use zebra_chain::primitives::zcash_history::{BlockCommitmentTreeRoots, Entry};
use zebra_chain::{orchard, sapling};

pub struct State {
    height: u32,
    /// Hash of the block at `height`, as explorers print it.
    hash: String,
    trees: NoteCommitmentTrees,
    /// Missing only right before the first block of an upgrade.
    history: Option<NonEmptyHistoryTree>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Cover {
    /// Every byte of the block follows from its header.
    All,
    /// First block of an upgrade. Its header commits to the history of the upgrade before, which
    /// this state does not have.
    WithoutSignatures,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || text.len() % 2 == 1 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

type Node = fn(&[u8]) -> Value;

/// A flag byte, then 32 bytes if it is 1.
fn optional(rest: &mut &[u8], node: Node) -> Option<Option<Value>> {
    let (flag, tail) = rest.split_first()?;
    *rest = tail;
    match flag {
        0 => Some(None),
        1 => {
            let (hash, tail) = rest.split_at_checked(32)?;
            *rest = tail;
            Some(Some(node(hash)))
        }
        _ => None,
    }
}
/// Turns a commitment tree in the form nodes give out into the form zebra-chain reads: optional
/// left leaf, optional right leaf, then the optional left siblings above. `node` writes one hash.
fn frontier(bytes: &[u8], node: Node) -> Option<Value> {
    let mut rest = bytes;
    let (left, right) = (optional(&mut rest, node)?, optional(&mut rest, node)?);
    let (count, tail) = rest.split_first()?;
    rest = tail;
    let mut size = u64::from(left.is_some()) + u64::from(right.is_some());
    let mut ommers = Vec::new();
    for level in 1..=*count {
        if let Some(hash) = optional(&mut rest, node)? {
            size += 1u64.checked_shl(level.into())?;
            ommers.push(hash);
        }
    }
    let leaf = match (left, right) {
        (Some(a), Some(b)) => json!({ "Right": [a, b] }),
        (Some(a), None) => json!({ "Left": a }),
        _ => return None,
    };
    let inner = json!({ "position": size - 1, "leaf": leaf, "ommers": ommers });
    Some(json!({ "inner": { "frontier": inner }, "cached_root": null }))
}

impl State {
    pub fn read(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let bytes = |key: &str| unhex(v.get(key)?.as_str()?);
        let (s, o, i) = (bytes("sapling")?, bytes("orchard")?, bytes("ironwood")?);
        let sapling: sapling::tree::NoteCommitmentTree =
            serde_json::from_value(frontier(&s, |h| json!({ "bytes": h }))?).ok()?;
        let orchard: orchard::tree::NoteCommitmentTree =
            serde_json::from_value(frontier(&o, |h| json!(h))?).ok()?;
        let ironwood: orchard::tree::NoteCommitmentTree =
            serde_json::from_value(frontier(&i, |h| json!(h))?).ok()?;
        // The library writes the same bytes again, so nothing was lost in between.
        if sapling.to_rpc_bytes() != s
            || orchard.to_rpc_bytes() != o
            || ironwood.to_rpc_bytes() != i
        {
            return None;
        }
        let height = u32::try_from(v.get("height")?.as_u64()?).ok()?;
        let history = match v.get("peaks") {
            None => None,
            Some(peaks) => {
                let peaks: Option<BTreeMap<u32, Entry>> = peaks
                    .as_object()?
                    .iter()
                    .map(|(at, entry)| {
                        let entry = json!({ "inner": unhex(entry.as_str()?)? });
                        Some((at.parse().ok()?, serde_json::from_value(entry).ok()?))
                    })
                    .collect();
                let size = u32::try_from(v.get("size")?.as_u64()?).ok()?;
                // A mountain range over n blocks has 2n - popcount(n) nodes.
                let first = NetworkUpgrade::current(&Network::Mainnet, Height(height))
                    .activation_height(&Network::Mainnet)?;
                let blocks = u64::from(height.checked_sub(first.0)?) + 1;
                if u64::from(size) != 2 * blocks - u64::from(blocks.count_ones()) {
                    return None;
                }
                let tree = NonEmptyHistoryTree::from_cache(
                    &Network::Mainnet,
                    size,
                    peaks?,
                    Height(height),
                );
                Some(tree.ok()?)
            }
        };
        Some(Self {
            height,
            hash: v.get("hash")?.as_str()?.into(),
            trees: NoteCommitmentTrees {
                sapling: Arc::new(sapling),
                orchard: Arc::new(orchard),
                ironwood: Arc::new(ironwood),
                ..Default::default()
            },
            history,
        })
    }

    pub fn write(&self) -> String {
        let mut v = json!({
            "height": self.height,
            "hash": self.hash,
            "sapling": hex(&self.trees.sapling.to_rpc_bytes()),
            "orchard": hex(&self.trees.orchard.to_rpc_bytes()),
            "ironwood": hex(&self.trees.ironwood.to_rpc_bytes()),
        });
        if let Some(tree) = &self.history {
            let mut peaks = Map::new();
            for (at, entry) in tree.peaks() {
                let entry = serde_json::to_value(entry).expect("an entry is plain bytes");
                let bytes: Vec<u8> = serde_json::from_value(entry["inner"].clone())
                    .expect("an entry is plain bytes");
                peaks.insert(at.to_string(), hex(&bytes).into());
            }
            v["size"] = tree.size().into();
            v["peaks"] = peaks.into();
        }
        v.to_string()
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Compares the commitment in the header of the next block and takes the block in.
    /// Leaves the state as it was if the block is refused.
    pub(crate) fn next(&mut self, block: &Arc<Block>) -> Result<Cover, Refused> {
        let height = block.coinbase_height().ok_or(Refused::OtherHeight)?;
        if height.0 != self.height + 1 || block.header.previous_block_hash.to_string() != self.hash
        {
            return Err(Refused::NotNext);
        }
        let upgrade = NetworkUpgrade::current(&Network::Mainnet, height);
        let first = upgrade.activation_height(&Network::Mainnet) == Some(height);
        let cover = match (&self.history, block.commitment(&Network::Mainnet)) {
            (Some(tree), Ok(Commitment::ChainHistoryBlockTxAuthCommitment(actual))) => {
                let expected = ChainHistoryBlockTxAuthCommitmentHash::from_commitments(
                    &tree.hash(),
                    &block.auth_data_root(),
                );
                if actual != expected {
                    return Err(Refused::Commitment);
                }
                Cover::All
            }
            (None, Ok(_)) if first => Cover::WithoutSignatures,
            _ => return Err(Refused::Commitment),
        };
        let mut trees = self.trees.clone();
        trees
            .update_trees_parallel(block)
            .map_err(|_| Refused::Commitment)?;
        let (sapling, orchard, ironwood) = (
            trees.sapling.root(),
            trees.orchard.root(),
            trees.ironwood.root(),
        );
        let roots = BlockCommitmentTreeRoots {
            sapling: &sapling,
            orchard: &orchard,
            ironwood: &ironwood,
        };
        match &mut self.history {
            Some(tree) => tree.push(Arc::clone(block), roots),
            None => NonEmptyHistoryTree::from_block(&Network::Mainnet, Arc::clone(block), roots)
                .map(|tree| self.history = Some(tree)),
        }
        .map_err(|_| Refused::Commitment)?;
        self.trees = trees;
        self.height = height.0;
        self.hash = block.hash().to_string();
        Ok(cover)
    }
}
