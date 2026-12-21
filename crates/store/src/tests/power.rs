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

#[test]
fn an_unread_power_state_counts_as_shut_down_and_no_row_as_on() {
    let dir = prw_types::fresh_dir("prw-store-power-read");
    let state_dir = StateDir::new(&dir);
    let power = Power::of(&state_dir);
    assert!(matches!(power.read(), Ok(false)));
    assert!(!power.is_off());

    power.set(false).unwrap();
    assert!(matches!(power.read(), Ok(true)));

    crate::testhelp::TestDb::rename_table(&state_dir.db(), "serve", "serve_gone").unwrap();
    assert!(power.read().is_err());
    assert!(power.is_off());

    std::fs::remove_dir_all(&dir).unwrap();
}
