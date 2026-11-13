use super::*;

#[test]
fn the_table_is_whole() {
    assert_eq!(table().check(), Ok(()));
}

#[test]
fn the_way_from_draft_runs_to_merged() {
    assert_eq!(Draft.way(), [Queued, ReviewingNow, Merged]);
    assert_eq!(Closed.way(), []);
}
