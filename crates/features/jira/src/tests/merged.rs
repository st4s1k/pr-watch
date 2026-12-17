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

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::names;

    proptest! {
        #[test]
        fn a_key_is_looked_for_in_any_text_without_stopping(
            text in Texts::new()
                .pieces(&["PRJ-12", "PRJ-1", "-", "PRJ-120 and PRJ-12"])
                .samples(&["waits for (PRJ-12) and \u{e9}PRJ-12\u{e9}", "\u{2014}PRJ-12"])
                .strategy()
        ) {
            if !text.contains("PRJ-12") {
                prop_assert!(!names(&text, "PRJ-12"));
            }
            let then = format!("{text} PRJ-12");
            prop_assert!(names(&then, "PRJ-12"));
        }
    }
}
