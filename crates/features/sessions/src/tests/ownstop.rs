use super::*;
use prw_store::store;

fn call(what: &str, result: &str, error: bool) -> Call {
    Call {
        what: what.into(),
        result: result.into(),
        error,
        refused: false,
        at: 100,
    }
}

#[test]
fn marks_prw_db_error_and_clears_on_other_turn() {
    let db = std::env::temp_dir().join(format!("prw-ownstop-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let stop = OwnStop::of(&conn, "s1");

    let db_err = call(
        r#"Bash {"command":"prw settled orders#167 f1 fixed"}"#,
        "prw: pr-watch.db: no such column: status",
        true,
    );
    stop.turn_ended(Some(&db_err)).unwrap();
    assert_eq!(
        stop.get(),
        Some(OwnStopMark {
            state: OwnStop::WAITS.into(),
            word: "settled".into(),
            tried: None,
        })
    );
    assert!(stop.is_held());

    stop.mark_told(500).unwrap();
    assert!(!stop.is_held());
    stop.turn_ended(Some(&db_err)).unwrap();
    assert_eq!(
        stop.get(),
        Some(OwnStopMark {
            state: OwnStop::WAITS.into(),
            word: "settled".into(),
            tried: Some(500),
        })
    );

    let ok_call = call("Bash prw settled orders#167 f1 fixed", "settled", false);
    stop.turn_ended(Some(&ok_call)).unwrap();
    assert_eq!(
        stop.get(),
        Some(OwnStopMark {
            state: OwnStop::BACK.into(),
            word: "settled".into(),
            tried: Some(500),
        })
    );
    assert!(!stop.is_held());

    stop.turn_ended(Some(&db_err)).unwrap();
    assert!(stop.is_held());
    stop.turn_ended(None).unwrap();
    assert_eq!(
        stop.get(),
        Some(OwnStopMark {
            state: OwnStop::WAITS.into(),
            word: "settled".into(),
            tried: Some(500),
        })
    );
    assert!(stop.is_held());

    stop.mark_told(600).unwrap();
    stop.turn_ended(Some(&ok_call)).unwrap();
    assert_eq!(stop.get(), None);
    let _ = std::fs::remove_file(&db);
}
