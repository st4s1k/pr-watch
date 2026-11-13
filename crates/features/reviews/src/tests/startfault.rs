use super::*;

#[test]
fn a_pass_is_reported_after_ten_minutes_once() {
    assert!(!due(0, WAIT - 60, None), "9 minutes");
    assert!(due(0, WAIT + 60, None), "11 minutes");
    assert!(!due(0, WAIT + 180, Some(0)), "reported already");
    assert!(due(1000, 1000 + WAIT + 60, Some(0)), "a newer pass");
}
