use super::*;

#[test]
fn the_fix_session_waits_ten_minutes() {
    let wait = Wait { since: 1_000 };
    assert!(!wait.over(1_000 + 9 * 60 + 59));
    assert!(wait.over(1_000 + 10 * 60));
    assert!(wait.over(1_000 + 3 * 3600));
    assert_eq!(wait.starts_at(1_000 + 9 * 60 + 59), Some(1_000 + WAIT));
    assert_eq!(wait.starts_at(1_000 + WAIT), None);
}
