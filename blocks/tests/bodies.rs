//! Four recorded mainnet blocks: formats 1, 4, 5, 6 and 7.
use std::collections::BTreeMap;
use std::sync::Arc;
use zattle_blocks::{check, Refused};
use zebra_chain::block::Block;
use zebra_chain::serialization::{ZcashDeserializeInto, ZcashSerialize};

const HEIGHTS: [u32; 4] = [1, 419_200, 2_726_400, 3_708_717];

fn raw(height: u32) -> Vec<u8> {
    let text = std::fs::read_to_string(format!("../fixtures/blocks/{height}.hex")).unwrap();
    let text = text.trim();
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}
fn parsed(height: u32) -> Block {
    raw(height).zcash_deserialize_into().unwrap()
}
/// The recorded header with other transactions.
fn altered(height: u32, change: impl Fn(&mut Block)) -> Result<(), Refused> {
    let mut block = parsed(height);
    let hash = block.hash().0;
    change(&mut block);
    check(height, hash, &block.zcash_serialize_to_vec().unwrap()).map(|_| ())
}

#[test]
fn recorded_blocks_fit_their_headers() {
    let expected = [
        BTreeMap::from([(1, 1)]),
        BTreeMap::from([(4, 1)]),
        BTreeMap::from([(4, 1), (5, 1)]),
        BTreeMap::from([(5, 1), (6, 1), (7, 1)]),
    ];
    for (height, versions) in HEIGHTS.into_iter().zip(expected) {
        let bytes = raw(height);
        let body = check(height, parsed(height).hash().0, &bytes).unwrap();
        assert_eq!((body.bytes, body.versions), (bytes.len(), versions));
    }
}
#[test]
fn other_transactions_are_refused() {
    const H: u32 = 3_708_717;
    assert_eq!(altered(H, |_| ()), Ok(()));
    let swapped = altered(H, |b| b.transactions.swap(1, 2));
    assert_eq!(swapped, Err(Refused::MerkleRoot));
    let missing = altered(H, |b| b.transactions.truncate(2));
    assert_eq!(missing, Err(Refused::MerkleRoot));
    let foreign = altered(H, |b| {
        b.transactions[1] = Arc::clone(&parsed(2_726_400).transactions[1])
    });
    assert_eq!(foreign, Err(Refused::MerkleRoot));
}
/// Three transactions and the same three with the last one twice have equal Merkle roots.
#[test]
fn a_repeated_last_transaction_is_noticed() {
    let twice = altered(3_708_717, |b| {
        b.transactions.push(Arc::clone(&b.transactions[2]))
    });
    assert_eq!(twice, Err(Refused::Duplicate));
}
#[test]
fn wrong_place_or_length_is_refused() {
    for height in HEIGHTS {
        let (bytes, hash) = (raw(height), parsed(height).hash().0);
        assert_eq!(check(height + 1, hash, &bytes), Err(Refused::OtherHeight));
        assert_eq!(check(height, [0; 32], &bytes), Err(Refused::OtherHeader));
        let long = [&bytes[..], &[0]].concat();
        assert_eq!(check(height, hash, &long), Err(Refused::Malformed));
        for cut in (0..bytes.len()).step_by(97) {
            assert_eq!(check(height, hash, &bytes[..cut]), Err(Refused::Malformed));
        }
    }
}
/// Up to format 4 the header covers every byte. From format 5 on the transaction ID leaves out
/// signatures and proofs. Changing those goes unnoticed here, and the documentation says so.
#[test]
fn every_byte_counts_only_up_to_format_4() {
    let unnoticed = |height: u32| {
        let (bytes, hash) = (raw(height), parsed(height).hash().0);
        (0..bytes.len())
            .filter(|&at| {
                let mut bad = bytes.clone();
                bad[at] ^= 1;
                check(height, hash, &bad).is_ok()
            })
            .count()
    };
    assert_eq!(unnoticed(1), 0);
    assert_eq!(unnoticed(419_200), 0);
    assert!(unnoticed(2_726_400) > 0);
}
