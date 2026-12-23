mod header;
use header::Header;
fn sample(i:u8)->Vec<u8>{
    let s=std::fs::read_to_string(format!("fixtures/header-{i}.hex")).unwrap();
    (0..s.len()).step_by(2).map(|p|u8::from_str_radix(&s[p..p+2],16).unwrap()).collect()
}
#[test]
fn genesis_fields(){
    let h=Header::parse(&sample(0)).unwrap();
    assert_eq!(h.version,4);
    assert_eq!(h.previous,[0;32]);
    assert_eq!(h.time,1477641360);
    assert_eq!(h.bits,0x1f07ffff);
    assert_eq!(&h.nonce[..2], &[0x57,0x12]);
    assert_eq!(h.commitment,[0;32]);
    assert_eq!(&h.merkle_root[..4], &[0xdb,0x4d,0x7a,0x85]);
}
#[test]
fn two_mainnet_round_trips(){
    for i in 0..=1 {
        let raw=sample(i);
        let h=Header::parse(&raw).unwrap();
        assert_eq!(h.encode(),raw);
        assert_eq!(h.time,[0x58130490,0x58137aac][i as usize]);
    }
}
#[test]
fn every_short_input_and_extra_byte(){
    let mut b=sample(1);
    for n in 0..b.len(){assert!(Header::parse(&b[..n]).is_none());}
    b.push(0);
    assert!(Header::parse(&b).is_none());
}
#[test]
fn invalid_solution_lengths(){
    for i in 140..143 {
        let mut b=sample(0);
        b[i]^=1;
        assert!(Header::parse(&b).is_none());
    }
}
#[test]
fn solution_is_opaque(){
    let mut b=sample(1);
    b[1486]^=1;
    assert_eq!(Header::parse(&b).unwrap().encode(),b);
}
