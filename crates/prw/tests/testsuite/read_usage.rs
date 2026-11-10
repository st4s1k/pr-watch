//! `prw read` with wrong arguments answers a usage line of the reads the calling session's kind may run: a review
//! session never sees `list`, a read only a chat may run (the guard refused it: "prw read takes refs, code, pr, prs,
//! log"). `prw` runs as a program; the session is a row of the database.
use crate::common;

use common::PRW;
use testkit::Sandbox;

/// The usage line `prw read pr` (a wrong call) answers the session `id` of `kind`.
fn usage(s: &Sandbox, id: &str, kind: &str) -> String {
    // the first command makes the database
    let run = s.prw(&["state", "list", "pr", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, ?2, '', '', '', '', '', 1, 'live')",
        [id, kind],
    )
    .unwrap();
    let run = s.prw_with(&[("PR_WATCH_BACKGROUND", id)], "", &["read", "pr"]);
    assert_ne!(run.code, 0, "{}", run.out);
    run.err
}

#[test]
fn a_review_session_s_read_usage_names_only_its_own_reads() {
    let s = Sandbox::new(PRW);
    let line = usage(&s, "orders-190-review", "review");
    for read in ["refs", "code <repo>", "pr <repo>", "prs", "log <repo>"] {
        assert!(line.contains(read), "{read} is missing: {line}");
    }
    for other in ["list", "<address>", "ticket", "board"] {
        assert!(!line.contains(other), "{other} is not a review's: {line}");
    }
}

#[test]
fn a_chat_s_read_usage_still_names_the_list() {
    let s = Sandbox::new(PRW);
    let line = usage(&s, "c0ffee00", "chat");
    for read in ["list", "<address>", "ticket <KEY>", "board", "pr <repo>"] {
        assert!(line.contains(read), "{read} is missing: {line}");
    }
}
