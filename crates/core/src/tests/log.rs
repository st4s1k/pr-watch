use super::*;

#[test]
fn a_day_is_expired_past_the_keep_days() {
    let now = clock::parse("2026-11-09").unwrap();
    assert!(!expired("2026-11-02", now, 7), "7 days old is kept");
    assert!(expired("2026-11-01", now, 7), "8 days old goes");
    assert!(!expired("not a day", now, 7));
}
