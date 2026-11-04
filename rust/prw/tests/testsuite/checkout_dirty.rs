//! A PR's checkout with unsaved changes, behind the PR's head: with a live session in it the session's owner is working
//! there; with none the changes are left from an earlier session, and Keep or Throw away moves it to the head.
//! `prw` as a program with real git on a temp remote and the fake claude.
use crate::common;

use common::gitworld::{git, picture, remote, send, Remote};
use common::server::Server;
use common::{wait, World, CONFIG};
use serde_json::json;
use std::path::PathBuf;

/// The checkout at the PR's head with `b.txt` edited, then a teammate's push: the checkout is behind and dirty.
fn behind_and_dirty(w: &World) -> (Remote, PathBuf, String) {
    let remote = remote(&w.s);
    send(&w.s, vec![picture(&remote.head, json!({}))]);
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let folder = PathBuf::from(run.out.trim());
    std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
    let theirs = remote.teammate_pushes(&w.s);
    send(&w.s, vec![picture(&theirs, json!({}))]);
    (remote, folder, theirs)
}

#[test]
fn a_dirty_checkout_with_no_session_says_the_changes_are_left_from_an_earlier_session() {
    let w = World::new(CONFIG);
    behind_and_dirty(&w);
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_ne!(run.code, 0);
    assert!(
        run.err
            .contains("Unsaved changes left from an earlier session"),
        "{}",
        run.err
    );
    assert!(
        !run.err.contains("its owner is working there"),
        "{}",
        run.err
    );
}

#[test]
fn a_dirty_checkout_with_a_live_session_keeps_its_owner_is_working_there() {
    let w = World::new(CONFIG);
    let (_, folder, _) = behind_and_dirty(&w);
    w.start(
        "fix167",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "167",
            "--ticket",
            "API-1",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let run = w.s.prw(&["checkout", "orders", "167"]);
    assert_ne!(run.code, 0);
    assert!(
        run.err.contains("its owner is working there"),
        "{}",
        run.err
    );
}

#[test]
fn keep_moves_a_change_that_does_not_clash_onto_the_head_staged() {
    let w = World::new(CONFIG);
    let (_, folder, theirs) = behind_and_dirty(&w);
    let run = w.s.prw(&["checkout-keep", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
    assert_eq!(
        git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
        "b.txt"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("b.txt")).unwrap(),
        "my fix\n"
    );
}

#[test]
fn keep_that_clashes_with_the_head_says_so_and_leaves_the_checkout_as_it_is() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    send(&w.s, vec![picture(&remote.head, json!({}))]);
    let run = w.s.prw(&["checkout", "orders", "167"]);
    let folder = PathBuf::from(run.out.trim());
    let before = remote.head.clone();
    std::fs::write(folder.join("mate.txt"), "mine\n").unwrap();
    let theirs = remote.teammate_pushes(&w.s);
    send(&w.s, vec![picture(&theirs, json!({}))]);
    let run = w.s.prw(&["checkout-keep", "orders", "167"]);
    assert_ne!(run.code, 0);
    assert!(run.err.contains("clash"), "{}", run.err);
    assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), before);
    assert_eq!(
        std::fs::read_to_string(folder.join("mate.txt")).unwrap(),
        "mine\n"
    );
}

#[test]
fn throw_away_leaves_a_clean_checkout_at_the_head() {
    let w = World::new(CONFIG);
    let (_, folder, theirs) = behind_and_dirty(&w);
    let run = w.s.prw(&["checkout-throw", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
    assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
    assert_eq!(
        std::fs::read_to_string(folder.join("b.txt")).unwrap(),
        "the thing\n"
    );
}

/// The card's button as the page sends it.
fn press(server: &Server, what: &str) -> serde_json::Value {
    let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what});
    server.api("POST", "/api/action", &body).json()
}

#[test]
fn the_keep_button_moves_the_changes_onto_the_head_and_starts_a_fix_session_there() {
    let w = World::new(CONFIG);
    let (_, folder, theirs) = behind_and_dirty(&w);
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "keep");
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
    assert_eq!(
        git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
        "b.txt"
    );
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

#[test]
fn the_keep_button_that_clashes_says_so_and_starts_no_session() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    send(&w.s, vec![picture(&remote.head, json!({}))]);
    let run = w.s.prw(&["checkout", "orders", "167"]);
    let folder = PathBuf::from(run.out.trim());
    std::fs::write(folder.join("mate.txt"), "mine\n").unwrap();
    let theirs = remote.teammate_pushes(&w.s);
    send(&w.s, vec![picture(&theirs, json!({}))]);
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "keep");
    server.stop();
    assert_eq!(said["ok"], false, "{said}");
    assert!(
        said["message"].as_str().unwrap().contains("clash"),
        "{said}"
    );
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    assert_eq!(
        std::fs::read_to_string(folder.join("mate.txt")).unwrap(),
        "mine\n"
    );
}

#[test]
fn the_throw_away_button_leaves_a_clean_checkout_at_the_head() {
    let w = World::new(CONFIG);
    let (_, folder, theirs) = behind_and_dirty(&w);
    let server = Server::start(&w.s, &[]);
    let said = press(&server, "throw");
    server.stop();
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
    assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
}
