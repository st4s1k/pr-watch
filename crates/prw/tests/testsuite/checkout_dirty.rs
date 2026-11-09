//! A PR's checkout with unsaved changes, behind the PR's head: with a live session in it the session's owner is working
//! there; with none the changes are left from an earlier session, and Keep or Throw away moves it to the head.
//! `prw` as a program with real git on a temp remote and the fake claude.
use crate::common;

use common::gitworld::{git, picture, remote, send, Remote};
use common::server::Server;
use common::{wait, World, CONFIG};
use serde_json::json;
use std::path::{Path, PathBuf};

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

/// A new file beside the edit: both are left over.
fn leave_a_new_file(folder: &Path) {
    std::fs::write(folder.join("notes.txt"), "scribbles\n").unwrap();
}

#[test]
fn throw_away_keeps_the_leftovers_in_a_stash_named_for_the_pr() {
    let w = World::new(CONFIG);
    let (_, folder, _) = behind_and_dirty(&w);
    leave_a_new_file(&folder);
    let run = w.s.prw(&["checkout-throw", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
    let list = git(&w.s, &folder, &["stash", "list"]);
    assert_eq!(list.lines().count(), 1, "{list}");
    assert!(list.contains("pr-watch: orders#167 leftovers 20"), "{list}");
    let kept = git(
        &w.s,
        &folder,
        &["stash", "show", "--include-untracked", "--name-only"],
    );
    assert_eq!(kept, "b.txt\nnotes.txt");
    let back = git(&w.s, &folder, &["show", "stash@{0}:b.txt"]);
    assert_eq!(back, "my fix");
}

#[test]
fn throw_away_on_a_clean_checkout_makes_no_stash() {
    let w = World::new(CONFIG);
    let (_, folder, _) = behind_and_dirty(&w);
    git(&w.s, &folder, &["checkout", "--", "b.txt"]);
    let run = w.s.prw(&["checkout-throw", "orders", "167"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(git(&w.s, &folder, &["stash", "list"]), "");
}

#[test]
fn the_card_names_the_leftover_files_for_the_dialog() {
    let w = World::new(CONFIG);
    let (_, folder, _) = behind_and_dirty(&w);
    leave_a_new_file(&folder);
    let server = Server::start(&w.s, &[]);
    let said = server.api("GET", "/api/status", &json!({}));
    server.stop();
    assert_eq!(said.code, 200, "{}", said.body);
    let state = said.json();
    let card = state["myPrs"]
        .as_array()
        .and_then(|cards| cards.iter().find(|one| one["number"] == 167))
        .unwrap_or_else(|| panic!("no PR 167 in {state:#}"));
    assert_eq!(
        card["thread"]["tell"]["leftovers"],
        json!(["b.txt", "notes.txt"]),
        "{card}"
    );
}

/// Reading the card runs `git status` in the checkout; it must not take the index lock to save refreshed file data,
/// or a press of Throw away at the same time fails with "could not write index".
#[test]
fn reading_the_card_leaves_the_checkouts_index_as_it_is() {
    let w = World::new(CONFIG);
    let (_, folder, _) = behind_and_dirty(&w);
    let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
    std::fs::File::options()
        .write(true)
        .open(folder.join("a.txt"))
        .unwrap()
        .set_modified(ahead)
        .unwrap();
    let index = git(
        &w.s,
        &folder,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    let before = std::fs::read(&index).unwrap();
    let server = Server::start(&w.s, &[]);
    let said = server.api("GET", "/api/status", &json!({}));
    server.stop();
    assert_eq!(said.code, 200, "{}", said.body);
    assert!(
        std::fs::read(&index).unwrap() == before,
        "the index changed"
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
