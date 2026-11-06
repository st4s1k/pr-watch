//! A fix start that fails is counted per PR: the third failure puts the PR in Your call with the reason; a start that
//! works clears the count. `prw` as a program with real git on a temp remote, a dirty checkout and the fake claude.
use crate::common;

use crate::pr_fix::{github, prw, CONFIG, FIX, T0, T10};
use common::gitworld::{git, kept, remote, Remote};
use common::server::Server;
use common::{wait, World};
use serde_json::json;
use std::path::PathBuf;

const COUNT: &str = "note:fixfails:%";

/// A PR in Fixing whose checkout has unsaved changes behind the head: no fix session can start in it.
pub(crate) fn dirty() -> (World, Remote, PathBuf) {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
    assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "on"]).code, 0);
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = PathBuf::from(run.out.trim());
    std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
    let theirs = remote.teammate_pushes(&w.s);
    github(&w, &remote, json!({"headRefOid": theirs}));
    (w, remote, folder)
}

pub(crate) const FIXING: &str = "orders#167";

pub(crate) fn check(w: &World) {
    let run = prw(w, T10, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn count(w: &World) -> Option<String> {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT value FROM serve WHERE name LIKE ?1",
        [COUNT],
        |row| row.get(0),
    )
    .ok()
}

#[test]
fn the_third_failed_fix_start_puts_the_pr_in_your_call_with_the_reason() {
    let (w, _, _) = dirty();
    check(&w);
    check(&w);
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing", "two failures retry");
    assert_eq!(count(&w).as_deref(), Some("2"));
    check(&w);
    let pr = kept(&w.s, FIXING);
    assert_eq!(pr["state"], "your_call");
    let why = pr["why"].as_str().unwrap();
    assert!(
        why.contains("The fix session did not start 3 times: ")
            && why.contains("Unsaved changes left from an earlier session"),
        "{why}"
    );
    assert!(w.session(FIX).is_none(), "no session started");
}

#[test]
fn a_start_that_works_in_between_clears_the_count() {
    let (w, _, folder) = dirty();
    check(&w);
    check(&w);
    assert_eq!(count(&w).as_deref(), Some("2"));
    git(&w.s, &folder, &["checkout", "--", "b.txt"]);
    check(&w);
    assert!(w.session(FIX).is_some(), "the start worked");
    assert_eq!(count(&w), None, "the count is cleared");
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
}

#[test]
fn throw_away_on_that_your_call_starts_the_fix_session_at_the_head_on_a_clean_copy() {
    let (w, _, folder) = dirty();
    for _ in 0..3 {
        check(&w);
    }
    assert_eq!(kept(&w.s, FIXING)["state"], "your_call");
    let stale = git(&w.s, &folder, &["rev-parse", "HEAD"]);
    let server = Server::start(&w.s, &[]);
    let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "throw"});
    let said = server.api("POST", "/api/action", &body).json();
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert_ne!(git(&w.s, &folder, &["rev-parse", "HEAD"]), stale);
    assert_eq!(
        std::fs::read_to_string(folder.join("b.txt")).unwrap(),
        "the thing\n"
    );
    assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
    let here = folder.to_string_lossy().into_owned();
    assert!(
        wait(|| w
            .sessions()
            .iter()
            .any(|one| one["kind"] == "fix" && one["folder"] == here.as_str())),
        "a fix session runs in the folder: {:?}",
        w.sessions()
    );
}
