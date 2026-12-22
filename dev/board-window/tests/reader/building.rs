use prw_dev::reader::building::open_start;

#[test]
fn open_start_ends_when_item_enters_shipping() {
    let lines = vec![
        "2026-12-11 10:00 [bugs] start: Example item (from its parked build abc1234)".into(),
        "2026-12-11 10:01 [bugs] abc1234 parses".into(),
    ];
    assert!(open_start(&lines).is_none());
}

#[test]
fn cloud_start_line_does_not_end_open_start_but_ready_does() {
    let mut lines = vec![
        "2026-12-11 10:00 [refactor 2] start: Cut look.rs::draw".into(),
        "2026-12-11 10:01 [refactor 2]   build session: cloud https://claude.ai/code/session_1 on cloud/refactor/cut".into(),
    ];
    assert_eq!(open_start(&lines), Some(0));
    lines.push(
        "2026-12-11 10:10 [refactor 2]   build session: READY abc1234 Cut look.rs::draw".into(),
    );
    assert!(open_start(&lines).is_none());
}
