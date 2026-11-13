use super::*;
use prw_core::pass::def;

#[test]
fn the_table_is_whole() {
    table().check().unwrap();
}

#[test]
fn the_pass_limits() {
    let limit = |state| def(state).limit;
    assert_eq!(
        limit(Pass::Queued),
        None,
        "a queued pass may wait for a hold"
    );
    assert_eq!(limit(Pass::Running), Some(10));
    assert_eq!(limit(Pass::Paused), Some(15));
}
