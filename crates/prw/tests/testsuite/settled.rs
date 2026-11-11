//! `prw settled` closes each item of a fix session with one of four outcomes, `prw your-call` hands a comment over, and
//! the old words answer one line that names the new word and change nothing.
use crate::common::fixworld::{at, item_state, told, B};
use crate::common::World;
use serde_json::Value;

fn run(w: &World, words: &[&str]) -> testkit::Run {
    at(w, B, words)
}

/// A world with f1 and a second finding f2.
fn with_f2() -> World {
    let w = told();
    let job = crate::common::gitworld::kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let found = [
        "state",
        "item",
        "orders#167",
        "f2",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    assert_eq!(run(&w, &found).code, 0);
    w
}

fn log(w: &World, name: &str) -> String {
    std::fs::read_to_string(w.s.state().join("logs").join(name)).unwrap_or_default()
}

fn hand(w: &World, what: &str) {
    assert_eq!(run(w, &["change", "orders", "167", what]).code, 0);
}

fn said(w: &World, id: &str) -> String {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT value FROM serve WHERE name = ?1",
        [format!("note:said:orders#167/{id}")],
        |row| row.get(0),
    )
    .unwrap_or_default()
}

#[test]
fn settled_fixed_on_a_finding_with_staged_code_is_fixed_locally() {
    let w = told();
    let diff = w.folder("diffs").join("f1.diff");
    std::fs::create_dir_all(diff.parent().unwrap()).unwrap();
    std::fs::write(&diff, "the fix\n").unwrap();
    let done = run(
        &w,
        &[
            "settled",
            "orders",
            "167",
            "f1",
            "fixed",
            "renamed",
            "--diff",
            diff.to_str().unwrap(),
        ],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(item_state(&w, "f1"), "fixed_locally");
    assert!(log(&w, "state-machine.log").contains("fixed"));
}

#[test]
fn settled_no_code_on_a_change_is_done_by_edited_and_never_fixed() {
    let w = told();
    hand(&w, "redraft the reply");
    let done = run(
        &w,
        &["settled", "orders", "167", "h1", "no-code", "redrafted"],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(item_state(&w, "h1"), "done");
    let machine = log(&w, "state-machine.log");
    let agree = machine.find("agree").expect("agree");
    let edited = machine.find("edited").expect("edited");
    assert!(agree < edited, "{machine}");
    assert!(!machine.contains("fixed"), "{machine}");
}

#[test]
fn settled_no_change_leaves_a_change_as_is_and_sends_a_finding_to_the_debate() {
    let w = told();
    hand(&w, "rename it");
    let left = run(
        &w,
        &[
            "settled",
            "orders",
            "167",
            "h1",
            "no-change",
            "the name stays",
        ],
    );
    assert_eq!(left.code, 0, "{}", left.err);
    assert_eq!(item_state(&w, "h1"), "left_as_is");
    assert!(log(&w, "state-machine.log").contains("leave"));
    let debated = run(
        &w,
        &["settled", "orders", "167", "f1", "no-change", "not needed"],
    );
    assert_eq!(debated.code, 0, "{}", debated.err);
    assert_eq!(item_state(&w, "f1"), "debating");
}

#[test]
fn settled_no_change_on_a_comment_keeps_the_note_and_writes_the_actions_log_line() {
    let w = told();
    let done = run(
        &w,
        &[
            "settled",
            "orders",
            "167",
            "t-1",
            "no-change",
            "out of scope",
        ],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(said(&w, "t-1"), "not changed: out of scope");
    let actions = log(&w, "actions.log");
    assert!(
        actions.contains("orders#167: t-1 settled no-change by session:"),
        "{actions}"
    );
}

#[test]
fn settled_not_mine_sets_not_relevant() {
    let w = with_f2();
    let done = run(
        &w,
        &[
            "settled",
            "orders",
            "167",
            "f2",
            "not-mine",
            "another ticket's",
        ],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(item_state(&w, "f2"), "not_relevant");
    assert_eq!(item_state(&w, "f1"), "open", "only the one named");
}

#[test]
fn settled_refuses_no_change_and_not_mine_without_a_why() {
    let w = told();
    for outcome in ["no-change", "not-mine"] {
        let refused = run(&w, &["settled", "orders", "167", "f1", outcome]);
        assert_ne!(refused.code, 0);
        assert!(refused.err.contains("say why"), "{}", refused.err);
    }
    assert_eq!(item_state(&w, "f1"), "open");
}

#[test]
fn your_call_sets_the_note_comment_your_call_set() {
    let w = told();
    let done = run(
        &w,
        &["your-call", "orders", "167", "t-1", "a matter of taste"],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(said(&w, "t-1"), "your call: a matter of taste");
}

#[test]
fn each_old_word_is_refused_with_the_new_word_and_changes_nothing() {
    let w = told();
    hand(&w, "rename it");
    let old: [&[&str]; 6] = [
        &["change-done", "orders", "167", "h1", "did it", "--no-code"],
        &["not-mine", "orders", "167", "why", "f1"],
        &["comment", "orders", "167", "t-1", "your call", "x"],
        &[
            "reply", "orders", "167", "f1", "Fixed.", "--folder", "/nowhere",
        ],
        &["reply", "orders", "167", "h1", "Edited.", "--description"],
        &["reply", "orders", "167", "f1", "Is it needed?"],
    ];
    for words in old {
        let run = run(&w, words);
        assert_ne!(run.code, 0, "{words:?}");
        assert!(
            run.err.contains("use prw settled"),
            "{words:?}: {}",
            run.err
        );
    }
    assert_eq!(item_state(&w, "f1"), "open");
    assert_eq!(item_state(&w, "h1"), "open");
    assert_eq!(said(&w, "t-1"), "");
}

#[test]
fn the_guard_lists_settled_and_your_call_for_a_fix_session_and_not_the_old_words() {
    let w = World::new(crate::common::fixworld::FIXING);
    let words: Value = w.s.prw(&["guard", "words", "fix", "--json"]).json();
    let names: Vec<String> = words.to_string().split('"').map(str::to_string).collect();
    for gone in ["not-mine", "comment", "change-done"] {
        assert!(!names.iter().any(|name| name == gone), "{gone}: {words}");
    }
    for here in ["settled", "your-call"] {
        assert!(names.iter().any(|name| name == here), "{here}: {words}");
    }
}

#[test]
fn settled_all_takes_every_open_item_and_a_list_with_an_unknown_id_closes_nothing() {
    let w = with_f2();
    let partial = run(&w, &["settled", "orders", "167", "f1,f9", "not-mine", "no"]);
    assert_ne!(partial.code, 0);
    assert_eq!(item_state(&w, "f1"), "open", "f1 waits: f9 is unknown");
    let all = run(
        &w,
        &[
            "settled",
            "orders",
            "167",
            "all",
            "not-mine",
            "another ticket's",
        ],
    );
    assert_eq!(all.code, 0, "{}", all.err);
    for id in ["f1", "f2"] {
        assert_eq!(item_state(&w, id), "not_relevant");
    }
}

#[test]
fn settled_reply_is_for_a_comment_only() {
    let w = told();
    let said = run(
        &w,
        &[
            "settled",
            "orders",
            "167",
            "f1",
            "no-change",
            "why",
            "--reply",
            "x",
        ],
    );
    assert_ne!(said.code, 0);
    assert_eq!(item_state(&w, "f1"), "open");
}
