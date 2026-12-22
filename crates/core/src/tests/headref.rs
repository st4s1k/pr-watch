use serde_json::json;

use super::HeadRef;

fn read(tip: &str, history: &[&str]) -> HeadRef {
    let nodes: Vec<_> = history
        .iter()
        .map(|oid| json!({"oid": oid, "messageHeadline": "A thing"}))
        .collect();
    serde_json::from_value(
        json!({"name": "feature/x", "target": {"oid": tip, "history": {"nodes": nodes}}}),
    )
    .expect("a branch")
}

#[test]
fn a_history_that_is_empty_or_starts_elsewhere_than_the_tip_is_an_error() {
    assert!(read("a1b2c3d", &["a1b2c3d", "e4f5a6b"]).check().is_ok());
    assert!(read("a1b2c3d", &["e4f5a6b"]).check().is_err());
    assert!(read("a1b2c3d", &[]).check().is_err());
}
