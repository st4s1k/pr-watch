use super::open_start;

#[test]
fn open_start_ends_when_item_enters_shipping() {
    let lines = vec![
        "2026-12-11 10:00 [bugs] start: Example item (from its parked build abc1234)".into(),
        "2026-12-11 10:01 [bugs] abc1234 parses".into(),
    ];
    assert!(open_start(&lines).is_none());
}
