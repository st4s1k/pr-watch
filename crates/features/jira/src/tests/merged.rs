use super::names;

#[test]
fn a_key_matches_only_as_a_whole_word() {
    assert!(names("PRJ-12 adds it", "PRJ-12"));
    assert!(names("waits for (PRJ-12)", "PRJ-12"));
    assert!(names("PRJ-120 and PRJ-12", "PRJ-12"));
    assert!(!names("PRJ-120 adds it", "PRJ-12"));
    assert!(!names("XPRJ-12 adds it", "PRJ-12"));
    assert!(!names("PRJ-12x", "PRJ-12"));
}

#[test]
fn a_smart_link_names_its_key_by_its_address() {
    let link = serde_json::json!({"type": "paragraph", "content": [
        {"type": "inlineCard", "attrs": {"url": "https://jira.example/browse/PRJ-12"}}]});
    assert!(names(&prw_core::jira::adf::plain(&link), "PRJ-12"));
}
