#[test]
fn genesis_is_not_a_child() { assert!(!follows(u32::MAX,0)); }
#[test]
fn maximum_height() { assert!(follows(u32::MAX-1,u32::MAX)); }
#[test]
fn rejects_gaps_and_duplicates() {
    assert!(!follows(22,24));
    assert!(!follows(22,22));
}
#[test]
fn ordered_time_only() {
    assert_eq!(interval(3,2),None);
    assert_eq!(interval(4,4),Some(0));
    assert_eq!(interval(0,u32::MAX),Some(u32::MAX));
}
#[test]
fn small_domain_oracle() {
    for a in 0..256u32 {
        for b in 0..256u32 {
            assert_eq!(follows(a,b), a.checked_add(1)==Some(b));
            assert_eq!(interval(a,b), b.checked_sub(a));
        }
    }
}
