use prw_dev::tips::Tips;

#[test]
fn the_owner_is_looked_for_first_then_any() {
    assert!(Tips::tip("Log", "").starts_with("Shows the runners"));
    assert!(Tips::tip("Log", "tests job").starts_with("Shows the tests job"));
    assert!(Tips::tip("Mark all seen", "tools").starts_with("Empties this lane"));
    assert!(Tips::tip("Mark all seen", "notifications").starts_with("Hides these"));
    assert_eq!(Tips::tip("Pause", "tools"), "");
    assert_eq!(Tips::switch_tip("workflows tools"), "workflows tools");
    assert!(Tips::switch_tip("Claude API credit").starts_with("On: "));
}
