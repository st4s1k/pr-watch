//! `prw` builds its root type, `App`, on every call. Here it does so over a state folder with nothing in it, and the
//! check of the empty database does nothing. `prw` runs as a program in the testkit's sandbox.
use crate::common;

use common::PRW;
use serde_json::json;
use testkit::Sandbox;

#[test]
fn a_check_on_an_empty_state_folder_does_nothing() {
    let s = Sandbox::new(PRW);
    std::fs::remove_file(s.state().join("config.json")).unwrap();

    let run = s.prw_at("2026-05-04 10:00", &["check", "--once", "--json"]);

    assert_eq!(run.code, 0, "{}", run.err);
    let report = run.json();
    assert_eq!(report["repos"], 0);
    assert_eq!(report["calls"], 0);
    assert_eq!(report["prs"], json!([]));
    assert_eq!(report["failed"], json!([]));
    assert_eq!(s.gh_calls(), Vec::<Vec<String>>::new());
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let moves: i64 = db
        .query_row("SELECT count(*) FROM moves", [], |row| row.get(0))
        .unwrap();
    assert_eq!(moves, 0, "a check with no repo moves nothing");
}
