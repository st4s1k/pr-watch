//! The old `pullnote` (dev/specs/rust-parity.md): after PR Watch pushed a PR's fixes, a Claude of yours on the PR's
//! branch whose checkout lacks that push hears once, at its prompt, to pull. `prw` runs as a program.
use crate::common::World;
use crate::session_page::{clone_of, git, hook, picture, CONFIG, T0};
use serde_json::json;

const SHA: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

/// A note of `prw serve`'s table, as the app keeps it.
fn note(w: &World, name: &str, value: &str) {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, ?2)",
        [name, value],
    )
    .unwrap();
}

/// PR Watch's push of the PR, as the push keeps it: its head, the items, the session that held the PR.
fn pushed(w: &World, sha: &str, own: &str) {
    let value = json!({"sha": sha, "ids": ["f1"], "own": own}).to_string();
    note(w, "note:pushed:orders#13", &value);
}

fn prompt(w: &World, session: &str, folder: &str) -> String {
    hook(w, "UserPromptSubmit", session, folder, &[])
}

#[test]
fn a_session_of_yours_behind_prw_s_push_is_told_once_to_pull() {
    let w = World::new(CONFIG);
    *w.now.borrow_mut() = T0.into();
    let mine = clone_of(&w, "orders", "feat-x");
    let facts =
        |head: &str| json!({"mine": true, "branch": "feat-x", "title": "Rename it", "head": head});
    picture(&w, "orders#13", facts(SHA));

    // Nothing pushed by PR Watch's own session yet: nothing to say.
    assert_eq!(prompt(&w, "s1", &mine), "");
    pushed(&w, SHA, "fix-orders#13-1");
    let told = prompt(&w, "s1", &mine);
    assert!(
        told.contains("PR Watch pushed a1b2c3d on feat-x: pull before you work")
            && told.contains("orders #13"),
        "{told}"
    );
    assert_eq!(prompt(&w, "s1", &mine), "", "once to this session");
    assert!(
        prompt(&w, "s2", &mine).contains("pull before you work"),
        "another session hears it"
    );

    // The session that held the PR for the push hears nothing; nor one you stopped telling the PR's work.
    assert_eq!(prompt(&w, "fix-orders#13-1", &mine), "");
    note(&w, "note:tellstopped:orders#13", "s3");
    assert_eq!(prompt(&w, "s3", &mine), "");

    // A later push moves the PR's head on: nobody hears of the old one.
    picture(
        &w,
        "orders#13",
        facts("0000000000000000000000000000000000000002"),
    );
    assert_eq!(prompt(&w, "s4", &mine), "");

    // A checkout that has the push (a commit of its own, pushed as it is) is not behind.
    let folder = std::path::Path::new(&mine);
    git(
        folder,
        &[
            "-c",
            "user.name=a",
            "-c",
            "user.email=a@b.c",
            "commit",
            "--allow-empty",
            "-qm",
            "x",
        ],
    );
    let head = std::process::Command::new("git")
        .args(["-C", &mine, "rev-parse", "HEAD"])
        .output()
        .unwrap();
    let head = String::from_utf8(head.stdout).unwrap().trim().to_string();
    pushed(&w, &head, "fix-orders#13-1");
    picture(&w, "orders#13", facts(&head));
    assert_eq!(prompt(&w, "s5", &mine), "", "the checkout has the push");
}
