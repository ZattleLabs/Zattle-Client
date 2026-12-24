//! The first five blocks after NU8 and the commitment trees right before it.
use zattle_blocks::commitment::{Cover, State};
use zattle_blocks::{check, check_all, Refused};
use zebra_chain::block::Block;
use zebra_chain::serialization::ZcashDeserializeInto;

const FIRST: u32 = 3_685_000;

fn raw(height: u32) -> Vec<u8> {
    let text = std::fs::read_to_string(format!("../fixtures/blocks/{height}.hex")).unwrap();
    let text = text.trim();
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}
fn hash(raw: &[u8]) -> [u8; 32] {
    let block: Block = raw.zcash_deserialize_into().unwrap();
    block.hash().0
}
fn start() -> String {
    std::fs::read_to_string("../fixtures/nu8-start.json").unwrap()
}
fn step(state: &mut State, height: u32) -> Result<Cover, Refused> {
    let raw = raw(height);
    check_all(height, hash(&raw), &raw, state).map(|(_, cover)| cover)
}
/// State after the block at `height`.
fn after(height: u32) -> State {
    let mut state = State::read(&start()).unwrap();
    for h in FIRST..=height {
        step(&mut state, h).unwrap();
    }
    state
}

#[test]
fn headers_cover_signatures_from_the_second_block_on() {
    let mut state = State::read(&start()).unwrap();
    assert_eq!(step(&mut state, FIRST), Ok(Cover::WithoutSignatures));
    for height in FIRST + 1..FIRST + 5 {
        assert_eq!(step(&mut state, height), Ok(Cover::All));
        // Writing and reading in between changes nothing.
        let text = state.write();
        state = State::read(&text).unwrap();
        assert_eq!((state.height(), state.write()), (height, text));
    }
}
/// The gap that the transaction IDs leave open is closed: no byte can change.
#[test]
fn every_byte_counts() {
    let height = FIRST + 4;
    let (raw, before) = (raw(height), after(height - 1).write());
    let hash = hash(&raw);
    let mut only_here = 0;
    for at in 0..raw.len() {
        let mut bad = raw.clone();
        bad[at] ^= 1;
        let ids_fit = check(height, hash, &bad).is_ok();
        only_here += usize::from(ids_fit);
        // Reading the state is slow, so do it only where the cheaper check let the block pass.
        if ids_fit {
            let mut state = State::read(&before).unwrap();
            let refused = check_all(height, hash, &bad, &mut state).unwrap_err();
            assert_eq!(refused, Refused::Commitment, "byte {at}");
            assert_eq!(state.write(), before, "a refused block leaves no trace");
        }
    }
    assert!(only_here > 0);
}
/// Whoever hands out the start cannot cheat with it.
#[test]
fn a_wrong_start_does_not_get_past_the_second_block() {
    for tree in ["sapling", "orchard", "ironwood"] {
        let good = start();
        let at = good.find(tree).unwrap() + tree.len() + 40;
        let digit = if &good[at..=at] == "0" { "1" } else { "0" };
        let mut state = State::read(&format!("{}{digit}{}", &good[..at], &good[at + 1..])).unwrap();
        assert_eq!(step(&mut state, FIRST), Ok(Cover::WithoutSignatures));
        assert_eq!(
            step(&mut state, FIRST + 1),
            Err(Refused::Commitment),
            "{tree}"
        );
    }
}
/// The same for a state in the middle of an upgrade, such as the published one.
#[test]
fn a_changed_history_is_noticed_at_the_next_block() {
    let good = after(FIRST + 2).write();
    let at = good.find("peaks").unwrap() + 40;
    let digit = if &good[at..=at] == "0" { "1" } else { "0" };
    let bad = format!("{}{digit}{}", &good[..at], &good[at + 1..]);
    match State::read(&bad) {
        None => (),
        Some(mut state) => assert_eq!(step(&mut state, FIRST + 3), Err(Refused::Commitment)),
    }
}
#[test]
fn blocks_have_to_follow_each_other() {
    let mut state = after(FIRST + 1);
    assert_eq!(step(&mut state, FIRST + 3), Err(Refused::NotNext));
    assert_eq!(step(&mut state, FIRST + 1), Err(Refused::NotNext));
    assert_eq!(step(&mut state, FIRST + 2), Ok(Cover::All));
}
#[test]
fn damaged_states_are_not_read() {
    let good = after(FIRST).write();
    for bad in [
        String::new(),
        "{}".into(),
        good.replace("height", "heigth"),
        good.replacen("\"01", "\"02", 1),
        good.replacen("\"01", "\"0", 1),
        good.replace("\"size\":1", "\"size\":3"),
    ] {
        assert_ne!(bad, good);
        assert!(State::read(&bad).is_none(), "{bad}");
    }
}
