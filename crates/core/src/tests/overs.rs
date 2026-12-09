use super::*;

#[test]
fn overs_lets_one_through_per_name_per_hour() {
    let mut overs = Overs::default();
    let t0 = 1_800_000_000;
    assert!(overs.due("github.call", t0));
    assert!(!overs.due("github.call", t0 + 600));
    assert!(overs.due("github.call", t0 + 3601));
    assert!(overs.due("jira.call", t0 + 600));
}
