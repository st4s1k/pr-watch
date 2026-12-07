use serde_json::json;

use super::*;

#[test]
fn a_check_runs_from_its_start_to_its_end_or_a_quarter_hour() {
    let began = clock::parse("2026-10-30T08:00:00Z").unwrap();
    let round = |ended: Value| json!({"startedAt": clock::stamp(began), "endedAt": ended});
    assert!(runs(&round(Value::Null), began + 60));
    assert!(!runs(&round(json!(clock::stamp(began + 30))), began + 60));
    assert!(!runs(&round(Value::Null), began + CHECK_LIMIT));
    assert!(!runs(&json!({}), began));
}
