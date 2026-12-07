use super::*;
use prw_store::store;

const STOP: &str = "API Error: Can't reach the API server (ENOTFOUND)";

#[test]
fn a_turn_end_moves_the_note_by_the_answer() {
    let db = std::env::temp_dir().join(format!("prw-netstop-{}.db", std::process::id()));
    let conn = store::open(&db).unwrap();
    let stop = NetStop::of(&conn, "s1");
    let after = |answer: Option<&str>| {
        stop.turn_ended(answer).unwrap();
        stop.get()
    };
    let note = |value: &str| Some(value.to_string());

    assert_eq!(after(Some(STOP)), note("due"));
    assert_eq!(after(Some(STOP)), note("due"));
    assert_eq!(after(None), note("due"));
    assert_eq!(after(Some("Staged the fix.")), None);

    stop.put("told").unwrap();
    assert_eq!(after(Some(STOP)), note("waits"));
    assert_eq!(after(Some(STOP)), note("waits"));
    assert_eq!(after(Some("Staged the fix.")), note("back"));
    assert_eq!(after(Some("Staged the fix.")), note("back"));
    assert_eq!(after(Some(STOP)), note("due"));
}
