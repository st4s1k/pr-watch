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

fn waits_after(what: &str, result: &str) -> Option<OwnStopMark> {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let stop = OwnStop::of(&conn, "s1");
    stop.turn_ended(Some(&call(what, result, true))).unwrap();
    stop.get()
}

fn waits_on_settled() -> OwnStopMark {
    OwnStopMark {
        state: OwnStop::WAITS.into(),
        word: "settled".into(),
        tried: None,
    }
}

#[test]
fn a_ticket_workflow_word_that_failed_on_the_database_waits() {
    assert_eq!(
        waits_after(
            r#"Bash {"command":"ticket-workflow settled orders 167 f1 fixed"}"#,
            "ticket-workflow: pr-watch.db: database is locked",
        ),
        Some(waits_on_settled())
    );
}

#[test]
fn each_name_of_the_tools_with_a_path_or_exe_waits_on_a_database_error() {
    for (what, result) in [
        (
            r#"Bash {"command":"pr-watch settled orders 167 f1 fixed"}"#,
            "pr-watch: pr-watch.db: database is locked",
        ),
        (
            r#"Bash {"command":"/opt/x/ticket-workflow settled orders 167 f1 fixed"}"#,
            "  ticket-workflow: pr-watch.db: database is locked",
        ),
        (
            r#"Bash {"command":"ticket-workflow.exe settled orders 167 f1 fixed"}"#,
            "ticket-workflow.exe: pr-watch.db: database is locked",
        ),
        (
            r#"Bash {"command":"prw settled orders#167 f1 fixed"}"#,
            "prw: pr-watch.db: no such column: status",
        ),
    ] {
        assert_eq!(
            waits_after(what, result),
            Some(waits_on_settled()),
            "{what}"
        );
    }
}

#[test]
fn another_program_that_prints_the_database_name_mid_line_does_not_wait() {
    assert_eq!(
        waits_after(
            r#"Bash {"command":"sqlite3 pr-watch.db .tables"}"#,
            "Error: in prepare, pr-watch.db: database is locked",
        ),
        None
    );
    assert_eq!(
        waits_after(
            r#"Bash {"command":"ticket-workflow settled orders 167 f1 fixed"}"#,
            "sqlite3: pr-watch.db: database is locked",
        ),
        None
    );
}
