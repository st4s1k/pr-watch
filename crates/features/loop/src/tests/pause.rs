use super::*;

#[test]
fn a_drop_shows_once_it_is_a_minute_old() {
    assert!(!shown(0.0) && !shown(59.9));
    assert!(shown(60.0) && shown(600.0));
}
