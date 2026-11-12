//! `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`: a session asks PR Watch to edit
//! its PR, and PR Watch makes the one `gh pr edit` call with only the flags named. `prw` runs as a program with the fake
//! gh; the PR is read by one check first, the session is a row of the database.
use crate::common;

use common::ghworld::{answer, mine, open_prs_with};
use testkit::{Run, Sandbox};

const CONFIG: &str =
    r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const BUILD: &str = "ORD-5-orders-168-build";
const FIX: &str = "ORD-5-orders-168-fix";
const OTHER: &str = "ORD-9-orders-190-build";

/// The PR 168 of yours, built on `feature/below`, read by one check; `listed` is the fake gh's list of the PRs from
/// that branch. The sessions: a build and a fix session on 168, a build session on PR 190.
fn world(listed: &str) -> Sandbox {
    let s = Sandbox::new(common::PRW);
    s.config(CONFIG);
    open_prs_with(
        &s,
        &[mine(
            168,
            ("h168", "feature/x-168", "feature/below"),
            "clean",
        )],
        vec![
            answer(&["pr", "list"], &["--head"], listed.into()),
            answer(&["pr", "edit"], &[], String::new()),
        ],
    );
    let run = s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    for (id, kind, key, pr) in [
        (BUILD, "build", "ORD-5", "orders#168"),
        (FIX, "fix", "ORD-5", "orders#168"),
        (OTHER, "build", "ORD-9", "orders#190"),
    ] {
        db.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES (?1, ?2, ?3, ?4, '', '', '', 1, 'running')",
            [id, kind, key, pr],
        )
        .unwrap();
    }
    s
}

fn below(state: &str, author: &str) -> String {
    format!(
        r#"[{{"number": 167, "state": "{state}", "author": {{"login": "{author}"}}, "headRefOid": "h167",
        "baseRefName": "main", "isCrossRepository": false}}]"#
    )
}

fn ask(s: &Sandbox, session: &str, words: &[&str]) -> Run {
    let mut all = vec!["pr-edit", "orders#168"];
    all.extend_from_slice(words);
    s.prw_with(&[("PR_WATCH_BACKGROUND", session)], "", &all)
}

fn edits(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.starts_with("pr edit"))
        .collect()
}

fn actions(s: &Sandbox) -> String {
    std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
}

fn refused(run: &Run) -> String {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
    run.err.trim().to_string()
}

fn edited_once(s: &Sandbox, run: &Run, call: &str, what: &str) {
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(edits(s), [call]);
    let said = actions(s);
    assert!(
        said.contains(what) && said.contains(BUILD),
        "{what}: {said}"
    );
}

#[test]
fn the_title_flag_edits_only_the_title() {
    let s = world("[]");
    let run = ask(&s, BUILD, &["--title", "ORD-5 New"]);
    edited_once(
        &s,
        &run,
        "pr edit 168 -R acme/orders --title ORD-5 New",
        "title",
    );
}

#[test]
fn the_body_file_flag_edits_only_the_description() {
    let s = world("[]");
    let file = s.home().join("body.md");
    std::fs::write(&file, "text\n").unwrap();
    let file = file.display().to_string();
    let run = ask(&s, BUILD, &["--body-file", &file]);
    edited_once(
        &s,
        &run,
        &format!("pr edit 168 -R acme/orders --body-file {file}"),
        "description",
    );
}

#[test]
fn the_base_flag_edits_only_the_base() {
    let s = world("[]");
    let run = ask(&s, BUILD, &["--base", "feature/other"]);
    edited_once(
        &s,
        &run,
        "pr edit 168 -R acme/orders --base feature/other",
        "base",
    );
}

#[test]
fn a_fix_session_is_refused_the_base() {
    let s = world("[]");
    let said = refused(&ask(&s, FIX, &["--base", "main"]));
    assert!(said.contains("never sets the base"), "{said}");
    assert!(edits(&s).is_empty());
}

#[test]
fn a_fix_session_edits_the_title() {
    let s = world("[]");
    let run = ask(&s, FIX, &["--title", "ORD-5 New"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(edits(&s).len(), 1);
}

#[test]
fn a_pr_that_is_not_the_sessions_own_is_refused() {
    let s = world("[]");
    let said = refused(&ask(&s, OTHER, &["--title", "x"]));
    assert!(said.contains("is not your PR"), "{said}");
    assert!(edits(&s).is_empty());
}

#[test]
fn a_word_with_no_flag_is_refused() {
    let s = world("[]");
    let run = ask(&s, BUILD, &[]);
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(run.err.contains("usage"), "{}", run.err);
    assert!(edits(&s).is_empty());
}

#[test]
fn the_base_is_refused_once_the_pr_below_merged() {
    let s = world(&below("MERGED", "me"));
    let said = refused(&ask(&s, BUILD, &["--base", "main"]));
    assert!(said.contains("Auto-rebase sets the base"), "{said}");
    assert!(edits(&s).is_empty());
}

#[test]
fn the_base_is_set_while_the_pr_below_is_open() {
    let s = world(&below("OPEN", "me"));
    let run = ask(&s, BUILD, &["--base", "main"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(edits(&s), ["pr edit 168 -R acme/orders --base main"]);
}

#[test]
fn the_base_is_set_on_a_plain_branch() {
    let s = world("[]");
    let run = ask(&s, BUILD, &["--base", "release/1"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(edits(&s), ["pr edit 168 -R acme/orders --base release/1"]);
}

#[test]
fn a_shell_with_no_session_on_the_pr_is_refused() {
    let s = world("[]");
    let run = s.prw(&["pr-edit", "orders#168", "--title", "x"]);
    assert!(refused(&run).contains("orders#168: no session of yours holds it"));
    assert!(edits(&s).is_empty());
}

#[test]
fn a_pr_of_the_sessions_ticket_is_edited_but_one_of_a_longer_key_is_not() {
    let s = world("[]");
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    db.execute("UPDATE sessions SET pr = '' WHERE id = ?1", [BUILD])
        .unwrap();
    db.execute(
        "UPDATE sessions SET pr = '', key = 'ORD-50' WHERE id = ?1",
        [OTHER],
    )
    .unwrap();
    let run = ask(&s, BUILD, &["--title", "ORD-5 New"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(refused(&ask(&s, OTHER, &["--title", "x"])).contains("is not your PR"));
    assert_eq!(edits(&s).len(), 1);
}

#[test]
fn a_build_sessions_edit_leaves_no_note_for_a_fix_sessions_description_reply() {
    let s = world("[]");
    assert_eq!(ask(&s, BUILD, &["--title", "ORD-5 New"]).code, 0);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let notes: i64 = db
        .query_row(
            "SELECT count(*) FROM serve WHERE name LIKE 'note:description_edited:%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        notes, 0,
        "the fix session's `settled no-code` finds nothing"
    );
}

#[test]
fn a_flag_with_no_value_is_refused() {
    let s = world("[]");
    let run = ask(&s, BUILD, &["--title", "x", "--base"]);
    assert_eq!(run.code, 2, "{}", run.err);
    assert!(edits(&s).is_empty());
}
