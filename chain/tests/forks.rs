//! Synthetic trees. Mining real competing headers is out of reach, so these tests feed the index
//! directly and skip `check`. They say nothing about proof of work.
mod common;
use common::Rng;
use primitive_types::U256;
use std::collections::HashMap;
use zattle_chain::check::{Checked, Hash};
use zattle_chain::index::{Change, Index, Refused, MAX_REORG};

fn id(n: u64) -> Hash {
    let mut h = [0; 32];
    h[..8].copy_from_slice(&n.to_le_bytes());
    h
}
fn block(n: u64, parent: u64, work: u64) -> Checked {
    Checked {
        hash: id(n),
        parent: id(parent),
        work: U256::from(work),
        time: 0,
    }
}
fn start() -> Index {
    Index::new(&block(1, 0, 1), 100)
}

#[test]
fn reorg_lists_both_branches() {
    let mut i = start();
    for (n, p) in [(2, 1), (3, 2), (4, 3)] {
        assert_eq!(i.insert(&block(n, p, 1)), Ok(Change::Extended));
    }
    assert_eq!(i.insert(&block(13, 2, 1)), Ok(Change::Side));
    assert_eq!(
        i.insert(&block(14, 13, 1)),
        Ok(Change::Side),
        "a tie keeps the branch seen first"
    );
    assert_eq!(
        i.insert(&block(15, 14, 1)),
        Ok(Change::Reorg {
            undo: vec![id(4), id(3)],
            apply: vec![id(13), id(14), id(15)]
        })
    );
    assert_eq!((i.best().height, i.best().hash), (104, id(15)));
}
#[test]
fn more_work_beats_more_blocks() {
    let mut i = start();
    for (n, p) in [(2, 1), (3, 2), (4, 3)] {
        i.insert(&block(n, p, 1)).unwrap();
    }
    assert!(matches!(
        i.insert(&block(20, 1, 10)),
        Ok(Change::Reorg { .. })
    ));
    assert_eq!(i.best().height, 101);
}
#[test]
fn unknown_duplicate_and_deep() {
    let mut i = start();
    assert_eq!(i.insert(&block(9, 8, 1)), Err(Refused::UnknownParent));
    assert_eq!(i.insert(&block(1, 0, 1)), Ok(Change::Known));
    for n in 2..=(MAX_REORG as u64 + 1) {
        i.insert(&block(n, n - 1, 1)).unwrap();
    }
    assert_eq!(
        i.insert(&block(5000, 1, 1)),
        Ok(Change::Side),
        "exactly at the limit"
    );
    i.insert(&block(MAX_REORG as u64 + 2, MAX_REORG as u64 + 1, 1))
        .unwrap();
    assert_eq!(i.insert(&block(5001, 1, 1)), Err(Refused::TooDeep));
    assert_eq!(
        i.insert(&block(5002, 5000, 9999)),
        Err(Refused::TooDeep),
        "a side branch cannot get around it"
    );
}
#[test]
fn height_does_not_wrap() {
    let mut i = Index::new(&block(1, 0, 1), u32::MAX);
    assert_eq!(i.insert(&block(2, 1, 1)), Err(Refused::HeightOverflow));
}
/// 300 random trees against a slow model that recomputes everything from the parent links.
#[test]
fn random_trees_match_a_naive_model() {
    let mut reorgs = 0;
    for seed in 0..300 {
        let mut r = Rng(seed);
        let mut i = start();
        let mut parents: HashMap<u64, (u64, u64)> = HashMap::from([(1, (0, 1))]);
        let mut active = vec![id(1)]; // Maintained only through reported changes.
        let mut best = 1;
        let total = |p: &HashMap<u64, (u64, u64)>, mut n: u64| {
            let mut sum = 0;
            while let Some((up, w)) = p.get(&n) {
                sum += w;
                n = *up;
            }
            sum
        };
        for n in 2..80 {
            let parent = n - 1 - r.below((n - 1).min(6));
            let w = 1 + r.below(3);
            let change = i.insert(&block(n, parent, w)).unwrap();
            parents.insert(n, (parent, w));
            if total(&parents, n) > total(&parents, best) {
                best = n;
            }
            match change {
                Change::Extended => active.push(id(n)),
                Change::Reorg { undo, apply } => {
                    reorgs += 1;
                    for h in undo {
                        assert_eq!(active.pop(), Some(h));
                    }
                    active.extend(apply);
                }
                other => assert_eq!(other, Change::Side),
            }
            assert_eq!(i.best().hash, id(best));
            assert_eq!(i.best().work, U256::from(total(&parents, best)));
            let mut chain = i.best_chain();
            chain.reverse();
            assert_eq!(chain, active);
        }
    }
    assert!(reorgs > 1000, "{reorgs}");
}
