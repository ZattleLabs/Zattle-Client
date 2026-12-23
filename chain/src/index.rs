//! Fork tracking over already checked headers. Pure memory, no I/O.
use crate::check::{Checked, Hash};
use primitive_types::U256;
use std::collections::HashMap;

/// Forks that branch off further below the best tip are refused.
/// Same number as `MAX_BLOCK_REORG_HEIGHT` in Zebra. The refusal rule is ours.
pub const MAX_REORG: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub hash: Hash,
    pub parent: Hash,
    pub height: u32,
    /// Work since the anchor, anchor included. Not the total since genesis unless anchored there.
    pub work: U256,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Seen before.
    Known,
    /// The best chain grew by this header.
    Extended,
    /// Stored on a branch with no more work than the best tip.
    Side,
    /// Another branch now has more work. Blocks in the order they must be undone and applied.
    Reorg { undo: Vec<Hash>, apply: Vec<Hash> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    UnknownParent,
    TooDeep,
    HeightOverflow,
}

pub struct Index {
    nodes: HashMap<Hash, Node>,
    anchor: Hash,
    best: Hash,
}

impl Index {
    /// The anchor is trusted: its own ancestry is never looked at.
    pub fn new(anchor: &Checked, height: u32) -> Self {
        let node = Node {
            hash: anchor.hash,
            parent: anchor.parent,
            height,
            work: anchor.work,
        };
        Self {
            nodes: HashMap::from([(node.hash, node)]),
            anchor: node.hash,
            best: node.hash,
        }
    }

    pub fn best(&self) -> &Node {
        &self.nodes[&self.best]
    }
    pub fn anchor(&self) -> &Node {
        &self.nodes[&self.anchor]
    }
    pub fn get(&self, hash: &Hash) -> Option<&Node> {
        self.nodes.get(hash)
    }
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        false // The anchor is always present.
    }

    /// Where a header would go. Changes nothing, so a caller can persist first.
    pub fn place(&self, h: &Checked) -> Result<Option<Node>, Refused> {
        if self.nodes.contains_key(&h.hash) {
            return Ok(None);
        }
        let parent = self.nodes.get(&h.parent).ok_or(Refused::UnknownParent)?;
        if self.best().height - self.fork_height(parent) > MAX_REORG {
            return Err(Refused::TooDeep);
        }
        let height = parent
            .height
            .checked_add(1)
            .ok_or(Refused::HeightOverflow)?;
        let work = parent.work.saturating_add(h.work);
        Ok(Some(Node {
            hash: h.hash,
            parent: h.parent,
            height,
            work,
        }))
    }

    /// Insert a node returned by [`place`](Self::place) on the same state.
    pub fn commit(&mut self, node: Node) -> Change {
        let (old, new) = (self.best, node.hash);
        // Strictly more work wins. On a tie the branch seen first stays.
        let wins = node.work > self.best().work;
        self.nodes.insert(new, node);
        if !wins {
            return Change::Side;
        }
        self.best = new;
        if node.parent == old {
            return Change::Extended;
        }
        let (undo, mut apply) = self.paths(old, new);
        apply.reverse();
        Change::Reorg { undo, apply }
    }

    pub fn insert(&mut self, h: &Checked) -> Result<Change, Refused> {
        Ok(match self.place(h)? {
            None => Change::Known,
            Some(node) => self.commit(node),
        })
    }

    /// Hashes from the tip down to the anchor.
    pub fn best_chain(&self) -> Vec<Hash> {
        let mut at = self.best;
        let mut out = vec![at];
        while at != self.anchor {
            at = self.nodes[&at].parent;
            out.push(at);
        }
        out
    }

    /// Height at which `from` meets the best chain.
    fn fork_height(&self, from: &Node) -> u32 {
        let (mut a, mut b) = (from, self.best());
        while a.hash != b.hash {
            if a.height >= b.height {
                a = &self.nodes[&a.parent];
            } else {
                b = &self.nodes[&b.parent];
            }
        }
        a.height
    }

    /// Both branches down to, and without, the common ancestor. Tips first.
    fn paths(&self, old: Hash, new: Hash) -> (Vec<Hash>, Vec<Hash>) {
        let (mut a, mut b) = (&self.nodes[&old], &self.nodes[&new]);
        let (mut undo, mut apply) = (vec![], vec![]);
        while a.hash != b.hash {
            if a.height >= b.height {
                undo.push(a.hash);
                a = &self.nodes[&a.parent];
            } else {
                apply.push(b.hash);
                b = &self.nodes[&b.parent];
            }
        }
        (undo, apply)
    }
}
