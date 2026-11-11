//! The words of the judge PR Watch wakes for a stuck session (`prw watch`), end to end with the fake claude: `log` prints
//! the watch log and the last calls, `note` leaves the session and says why in the log, `close` ends it.
use crate::common;

use common::reviewsworld::{card, check, github, serve, status, CONFIG, T1};
use common::World;

fn fix_session(w: &World) -> String {
    let at = w.folder("fix");
    let said = w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--folder",
            at.to_str().unwrap(),
            "--pr",
            "201",
        ],
    );
    assert_eq!(said["result"], "started", "{said}");
    said["id"].as_str().unwrap().to_string()
}

#[test]
fn the_judge_reads_the_log_leaves_the_session_with_a_why_and_closes_one() {
    let w = World::new(CONFIG);
    let id = fix_session(&w);

    let note = w.run(&[], "", &["watch", "note", &id, "a", "long", "build"]);
    assert_eq!(note.code, 0, "{}", note.err);
    let log = w.run(&[], "", &["watch", "log", &id]);
    assert_eq!(log.code, 0, "{}", log.err);
    assert!(log.out.contains("Watch log:"), "{}", log.out);
    assert!(log.out.contains("left alone: a long build"), "{}", log.out);
    assert!(log.out.contains("Last calls:"), "{}", log.out);

    let close = w.run(&[], "", &["watch", "close", &id, "nothing", "moves"]);
    assert_eq!(close.code, 0, "{}", close.err);
    assert_eq!(w.state_of(&id), "ended");
    let again = w.run(&[], "", &["watch", "note", &id, "x"]);
    assert_ne!(again.code, 0, "an ended session is no one to look at");
}

#[test]
fn a_watch_session_may_run_only_the_watch_word() {
    let w = World::new(CONFIG);
    let table = w.s.prw(&["guard", "words", "watch", "--json"]).json();
    let names: Vec<&str> = table["words"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|word| word["name"].as_str())
        .collect();
    assert_eq!(names, ["watch"]);
}

/// The newest line shows grey under the session's row on its card (dashboard/ui/minemove/minemove.js reads `watch` of
/// the card's live line) and all its lines in the Sessions sheet (dashboard/ui/sessions/sessions.js reads `watchlog`).
#[test]
fn the_card_and_the_sessions_sheet_carry_the_watch_log() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let id = fix_session(&w);
    let said = w.run(&[], "", &["watch", "note", &id, "a", "long", "build"]);
    assert_eq!(said.code, 0, "{}", said.err);

    let server = serve(&w, T1);
    let live = card(&status(&server), 201)["live"].clone();
    let sheet = server
        .api("GET", "/api/sessions", &serde_json::json!({}))
        .json();
    server.stop();
    let watch = live[0]["watch"].as_str().unwrap_or_default();
    assert!(watch.contains("left alone: a long build"), "{live}");
    let row = sheet["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id.as_str());
    let lines = row.map_or(&serde_json::Value::Null, |row| &row["watchlog"]);
    assert_eq!(lines.as_array().map(Vec::len), Some(1), "{sheet}");
}
