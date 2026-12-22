mod unit;

use crate::common;
use common::{card, click, commit_files, drawn_from, fold, picture, quiet, Tools, H, WIDE};
use egui_kittest::kittest::{By, Queryable};
use prw_dev::Board;
use std::fs;

const SRC: &str = "dev/board-window/src/a.rs";
const TEST: &str = "dev/board-window/tests/a.rs";

fn start(name: &str) -> (Tools, String) {
    let t = Tools::new(name);
    let first = commit_files(&t, "First", &[(SRC, "0")]);
    (t, first)
}

fn program(t: &Tools, subject: &str) -> String {
    commit_files(t, subject, &[(SRC, subject)])
}

fn window(t: &Tools, built: &str) -> H {
    let mut b = Board::new(quiet());
    b.keep_seen(t.path());
    b.keep_built(t.path(), Some(built));
    drawn_from(b, WIDE)
}

fn kept(t: &Tools) -> String {
    let text = fs::read_to_string(t.path().join("state/.board-built")).unwrap();
    let last: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    last["sha"].as_str().unwrap().to_string()
}

#[test]
fn no_file_kept_before_is_no_note_and_the_file_is_written() {
    let (t, first) = start("news-first");
    let h = window(&t, &first);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "a first start told of changes"
    );
    assert_eq!(kept(&t), first);
}

#[test]
fn the_program_commits_since_the_last_start_are_one_note() {
    let (t, first) = start("news-note");
    t.file("state/.board-built", &first);
    program(&t, "Older words");
    program(&t, "Newer words");
    commit_files(&t, "Only a test changed", &[(TEST, "x")]);
    let built = program(&t, "Newest words");
    let mut h = window(&t, &built);
    assert_eq!(kept(&t), built, "the window did not write its own commit");
    fold(&mut h, "Notifications");
    h.get_by_label("Devboard updated: 3 changes");
    for title in ["Older words", "Newer words", "Newest words"] {
        h.get_by_label(title);
    }
    assert!(h.query_by_label("Only a test changed").is_none());
    assert!(
        h.query_by_label("Show all").is_none() && h.query_by_label("fold Show all").is_none(),
        "three titles need no fold"
    );
}

#[test]
fn one_change_is_said_in_the_singular() {
    let (t, first) = start("news-one");
    t.file("state/.board-built", &first);
    let built = program(&t, "The one");
    let mut h = window(&t, &built);
    fold(&mut h, "Notifications");
    h.get_by_label("Devboard updated: 1 change");
}

#[test]
fn a_start_on_the_same_commit_says_nothing() {
    let (t, first) = start("news-same");
    t.file("state/.board-built", &first);
    let built = program(&t, "Once");
    drop(window(&t, &built));
    let h = window(&t, &built);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "the same build told again"
    );
}

#[test]
fn dismissed_it_stays_gone_after_a_restart() {
    let (t, first) = start("news-dismiss");
    t.file("state/.board-built", &first);
    let built = program(&t, "Dismissed words");
    let mut h = window(&t, &built);
    fold(&mut h, "Notifications");
    click(&mut h, "Dismiss", 0);
    assert!(h.query_by_label("fold Notifications").is_none());
    t.file("state/.board-built", &first);
    let h = window(&t, &built);
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "a restart brought the dismissed note back"
    );
}

#[test]
fn past_eight_titles_a_show_all_fold_holds_the_rest() {
    let (t, first) = start("news-fold");
    t.file("state/.board-built", &first);
    let mut built = first.clone();
    for n in 1..=10 {
        built = program(&t, &format!("Change number {n}"));
    }
    let mut h = window(&t, &built);
    fold(&mut h, "Notifications");
    h.get_by_label("Devboard updated: 10 changes");
    for n in 3..=10 {
        h.get_by_label(&format!("Change number {n}"));
    }
    for n in [1, 2] {
        assert!(h.query_by_label(&format!("Change number {n}")).is_none());
    }
    fold(&mut h, "Show all");
    for n in [1, 2] {
        h.get_by_label(&format!("Change number {n}"));
    }
    let cut = By::new().predicate(|n| {
        n.label()
            .or_else(|| n.value())
            .is_some_and(|t| t.starts_with("and ") && t.ends_with(" more"))
    });
    assert!(h.query_all(cut).next().is_none(), "an \"and N more\" cut");
}

#[test]
fn picture_of_the_note() {
    let (t, first) = start("news-picture");
    t.file("state/.board-built", &first);
    let mut built = first.clone();
    for title in [
        "After /settle the chat clears and resumes through a small Claude Code mod, so no key lands in a message being typed",
        "The devboard keeps a card's folds over a restart",
        "A lane's Done card shows one row since it was last marked",
        "The devboard's Done card counts since the last mark",
        "Restart to update waits while a popup is open",
        "The Tests lane shows its last failure",
        "Notifications fold when empty",
        "The queue card sorts by size",
        "The usage chart keeps its day over a restart",
        "The Status popup names the slow read",
    ] {
        built = program(&t, title);
    }
    let mut h = window(&t, &built);
    fold(&mut h, "Notifications");
    let frame = card(&h, "NOTIFICATIONS").frame;
    picture(&mut h, "devboard-update-notes", Some(frame));
}

#[test]
fn a_commit_of_only_a_dev_command_is_no_update_note() {
    let (t, first) = start("news-quiet");
    t.file("state/.board-built", &first);
    commit_files(
        &t,
        "The topics command changed",
        &[("dev/board-window/src/topics.rs", "x")],
    );
    let built = program(&t, "Window words");
    let mut h = window(&t, &built);
    fold(&mut h, "Notifications");
    h.get_by_label("Devboard updated: 1 change");
    h.get_by_label("Window words");
    assert!(h.query_by_label("The topics command changed").is_none());
}
