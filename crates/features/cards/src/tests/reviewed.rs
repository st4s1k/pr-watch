use super::*;

#[test]
fn the_table_is_whole() {
    Reviewed::table().check().unwrap();
}

#[test]
fn the_way_from_draft_runs_to_merged() {
    assert_eq!(Draft.way(), [Queued, ReviewingNow, Merged]);
    assert_eq!(Closed.way(), []);
}
