use proptest::prelude::*;
use serde_json::json;
use testkit::Texts;

use crate::bodydiff::BodyDiff;
use crate::draft::Draft;

fn bodies() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&["# ", "## Criteria\n", "1. ", "2. ", "\r\n", "labels=", "link=", "unlink=", "blocks PRJ-1", "ORD-12", " · ", "(", ")", ","])
        .samples(&[
            "# PRJ-1 \u{b7} Retry the feed\n\nIt retries.\n\n## Acceptance criteria\n1. It stops after three tries.\n2. It logs each try.\n",
            "Line one.\nLine two \u{e9}\u{2014}.\n\nLine three.\n",
            "assignee=a-1 (Ann Lee)",
            "link=blocks PRJ-12",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn two_bodies_are_compared_without_stopping(before in bodies(), after in bodies()) {
        let diff = BodyDiff::new(&before, &after).value();
        prop_assert!(diff.is_object() || diff.is_array() || diff.is_null());
        let same = BodyDiff::new(&before, &before).value();
        prop_assert_eq!(BodyDiff::new(&before, &before).value(), same);
    }

    #[test]
    fn a_body_and_a_field_said_in_the_chat_are_taken_without_stopping(text in bodies(), pair in bodies()) {
        let mut draft = json!({"version": 0, "body": "", "history": [], "shown": {}, "fields": {"summary": "", "labels": [], "links": []}});
        let _ = Draft::set_body(&mut draft, &text);
        let _ = Draft::criteria(&text);
        let _ = Draft::short(&text);
        if let Ok(read) = Draft::parse(&pair) {
            let _ = Draft::set_fields(&mut draft, &[read]);
        }
        let _ = Draft::lines(&draft);
        let _ = Draft::shown(&draft, "summary");
    }
}
