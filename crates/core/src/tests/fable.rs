use super::*;

fn fall(conn: &Connection, now: i64, model: &str, effort: &str) -> Option<String> {
    Fable::fall_back(conn, now, model, effort)
}

#[test]
fn a_fable_start_runs_on_opus_one_effort_up_while_fable_is_limited() {
    let mut conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    assert_eq!(fall(&conn, 100, "fable", "high"), None);
    Fable::mark(&mut conn, 200).unwrap();
    assert_eq!(fall(&conn, 100, "fable", "high").as_deref(), Some("xhigh"));
    assert_eq!(
        fall(&conn, 100, "claude-fable-5-2", "max").as_deref(),
        Some("max")
    );
    assert_eq!(fall(&conn, 100, "fable", "").as_deref(), Some(""));
    // an Opus start and a later time are as they were
    assert_eq!(fall(&conn, 100, "opus", "high"), None);
    assert_eq!(fall(&conn, 200, "fable", "high"), None);
}
