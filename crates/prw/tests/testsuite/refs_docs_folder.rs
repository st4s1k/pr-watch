//! A reference folder with no git, read live from disk: a sync records kind docs and a hash of its files that follows
//! them (hidden names left out), and `prw read refs ls|show|grep|diff|permalink` read the files as they are now.
use crate::common;

use std::fs;

use common::PRW;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use testkit::Sandbox;

fn folder() -> (Sandbox, std::path::PathBuf) {
    let s = Sandbox::new(PRW);
    let notes = s.home().join("team-notes");
    fs::create_dir_all(notes.join("guides")).unwrap();
    fs::write(notes.join("guides/onboarding.md"), "start with the queue\n").unwrap();
    fs::write(notes.join(".secret.md"), "queue hidden\n").unwrap();
    s.config(&json!({"me": "me", "reference_repos": [notes.to_string_lossy()]}).to_string());
    (s, notes)
}

fn record(s: &Sandbox) -> Value {
    let all: Value =
        serde_json::from_str(&fs::read_to_string(s.state().join("refs.json")).unwrap()).unwrap();
    all.as_object().unwrap().values().next().unwrap().clone()
}

#[test]
fn a_sync_of_a_plain_folder_records_docs_and_a_hash_that_follows_its_files() {
    let (s, notes) = folder();
    assert_eq!(s.prw(&["read", "refs", "sync"]).code, 0);
    let first = record(&s);
    assert_eq!(first["kind"], "docs");
    assert_eq!(first["branch"], Value::Null);
    let file = Sha256::digest(b"start with the queue\n");
    let file: String = file.iter().map(|b| format!("{b:02x}")).collect();
    let mut sum = Sha256::new();
    sum.update(format!("guides/onboarding.md\0{file}\n"));
    let expected: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(first["sha"], json!(expected));

    // nothing changed, or only a hidden file: the same hash
    fs::write(notes.join(".more"), "x").unwrap();
    s.prw(&["read", "refs", "sync"]);
    assert_eq!(record(&s)["sha"], first["sha"]);
    // a file changed: another hash
    fs::write(notes.join("guides/onboarding.md"), "start elsewhere\n").unwrap();
    s.prw(&["read", "refs", "sync"]);
    assert_ne!(record(&s)["sha"], first["sha"]);
    let said = s.prw(&["read", "refs", "status"]).out;
    assert!(
        said.contains(&format!(
            "docs {}",
            &record(&s)["sha"].as_str().unwrap()[..7]
        )),
        "{said}"
    );
}

#[test]
fn ls_show_grep_and_diff_read_a_plain_folder_from_disk() {
    let (s, notes) = folder();
    assert_eq!(s.prw(&["read", "refs", "sync"]).code, 0);
    assert_eq!(
        s.prw(&["read", "refs", "ls", "team-notes"]).out,
        "guides/\n"
    );
    assert_eq!(
        s.prw(&["read", "refs", "ls", "team-notes", "guides"]).out,
        "onboarding.md\n"
    );
    // an edit after the sync counts: the folder is read live
    fs::write(
        notes.join("guides/onboarding.md"),
        "start with the queue, edited\n",
    )
    .unwrap();
    let shown = s.prw(&["read", "refs", "show", "team-notes", "guides/onboarding.md"]);
    assert_eq!(shown.out, "start with the queue, edited\n", "{}", shown.err);
    let found = s.prw(&["read", "refs", "grep", "queue", "team-notes"]);
    assert_eq!(found.code, 0, "{}", found.err);
    assert!(
        found.out.contains("team-notes:guides/onboarding.md:1:"),
        "{}",
        found.out
    );
    assert!(!found.out.contains(".secret"), "{}", found.out);
    assert_eq!(
        s.prw(&["read", "refs", "grep", "nowhere", "team-notes"])
            .code,
        1
    );
    let diff = s.prw(&[
        "read",
        "refs",
        "diff",
        "team-notes",
        "abc",
        "--",
        "guides/onboarding.md",
    ]);
    assert_eq!(
        diff.out, "== guides/onboarding.md\nstart with the queue, edited\n",
        "{}",
        diff.err
    );
    // a read stays inside the folder: no climbing out, no hidden file, no link
    std::os::unix::fs::symlink(s.home(), notes.join("out")).unwrap();
    for target in [
        "../team-notes/guides/onboarding.md",
        ".secret.md",
        "out/team-notes/.secret.md",
    ] {
        let run = s.prw(&["read", "refs", "show", "team-notes", target]);
        assert_eq!(run.code, 1, "{target}");
    }
    let gone = s.prw(&[
        "read",
        "refs",
        "diff",
        "team-notes",
        "abc",
        "--",
        "guides/removed.md",
    ]);
    assert_eq!(gone.out, "== guides/removed.md\n(not there)\n");
    assert_eq!(
        s.prw(&[
            "read",
            "refs",
            "permalink",
            "team-notes",
            "guides/onboarding.md"
        ])
        .out,
        "team-notes/guides/onboarding.md\n"
    );
}
