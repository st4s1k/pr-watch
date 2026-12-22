use crate::common;
use common::Tools;
use prw_dev::cmds::groomcheck::sweep::{due, Seen, Sweep};
use prw_dev::cmds::groomcheck::{run_at, tend_at, tick_at};
use prw_dev::Error;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const T0: i64 = 1_793_000_000;
const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;

fn args(w: &[&str]) -> Vec<String> {
    w.iter().map(std::string::ToString::to_string).collect()
}

fn check(t: &Tools, w: &[&str], now: i64) -> String {
    run_at(t.path(), &args(w), now).unwrap()
}

fn flags(t: &Tools) -> Vec<(String, String, String)> {
    let out = check(t, &[], T0);
    let line = |l: &str| {
        let (lane, rest) = l.split_once(" · ")?;
        let (title, why) = rest.split_once(": ")?;
        Some((lane.to_string(), title.to_string(), why.to_string()))
    };
    out.lines().filter_map(line).collect()
}

fn why_of(t: &Tools, title: &str) -> Vec<String> {
    flags(t)
        .into_iter()
        .filter(|f| f.1 == title)
        .map(|f| f.2)
        .collect()
}

fn git(t: &Tools, w: &[&str]) {
    let repo = t.path().parent().unwrap();
    let ok = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(w)
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{w:?}: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

fn repo_file(t: &Tools, rel: &str, text: &str) {
    let at = t.path().parent().unwrap().join(rel);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
}

fn commit_all(t: &Tools, message: &str) {
    git(t, &["add", "-A"]);
    git(t, &["commit", "-q", "-m", message]);
}

fn worded(t: &Tools, sub: &str, id: &str, extra: Value, text: &str) {
    t.item(sub, id, extra);
    t.file(&format!("queue/items/{id}.md"), &format!("{text}\n"));
}

fn done(t: &Tools, id: &str) {
    t.item("done/refactor", id, json!({"done": {"sha": "abc1234"}}));
}

fn stale_waits(t: &Tools) {
    for id in [
        "rust-switch",
        "rust-parity-check-part-2",
        "port-a",
        "port-b",
    ] {
        done(t, id);
    }
    t.item("parked/refactor", "rust-session-screen", json!({"title": "Rust session screen.", "needs": ["rust-switch"], "parked": {"at": "2026-10-31 03:26", "why": "unpark it after the parity check ships"}}));
    t.item("parked/refactor", "python-goes", json!({"title": "The old Python app goes.", "needs": ["port-a", "port-b"], "parked": {"at": "2026-11-04 10:00", "why": "the fix session failed"}}));
    t.item("parked/refactor", "rust-parity-run-both", json!({"title": "Run both apps once.", "needs": ["rust-parity-check-part-2"], "parked": {"at": "2026-11-01 09:00", "why": "a question to the maintainer"}}));
    t.item("later/refactor", "pr-review-two-checks", json!({"title": "PR review has two checks.", "needs": ["port-a", "port-b"], "valuable": "put it back once the port works as before"}));
}

#[test]
fn the_four_waits_that_were_done_are_flagged_in_every_lane_and_place() {
    let t = Tools::new("gc-stale");
    stale_waits(&t);
    t.item("parked/refactor", "still-waits", json!({"title": "Still waits.", "needs": ["not-done-yet"], "parked": {"at": "2026-11-01 09:00", "why": "w"}}));
    t.item(
        "refactor",
        "not-done-yet",
        json!({"title": "Not done yet."}),
    );
    t.item(
        "refactor",
        "queued-met",
        json!({"title": "Queued with met needs.", "needs": ["port-a"]}),
    );
    check(&t, &[], T0);
    for title in [
        "Rust session screen",
        "The old Python app goes",
        "Run both apps once",
        "PR review has two checks",
    ] {
        let why = why_of(&t, title);
        assert_eq!(why.len(), 1, "{title}: {why:?}");
        assert!(why[0].contains("its needs are all done"), "{why:?}");
    }
    assert!(why_of(&t, "Still waits").is_empty() && why_of(&t, "Queued with met needs").is_empty());
    assert!(flags(&t)
        .iter()
        .any(|f| (f.0.as_str(), f.1.as_str()) == ("refactor", "Rust session screen")));
    assert_eq!(
        why_of(&t, "Rust session screen")[0],
        "parked, and its needs are all done: is it still waiting?"
    );
}

#[test]
fn a_part_need_is_no_missing_item_and_counts_met_when_built() {
    let t = Tools::new("gc-parts");
    t.item("refactor", "x", json!({"title": "Eight steps."}));
    t.file(
        "queue/items/x.md",
        "Built in 8 parts\nPart 5 built 2026-11-01: five\n",
    );
    t.item("parked/refactor", "met", json!({"title": "Needs part 5.", "needs": ["x#5"], "parked": {"at": "2026-11-01 09:00", "why": "w"}}));
    t.item("parked/refactor", "unmet", json!({"title": "Needs part 6.", "needs": ["x#6"], "parked": {"at": "2026-11-01 09:00", "why": "w"}}));
    check(&t, &[], T0);
    assert_eq!(
        why_of(&t, "Needs part 5"),
        ["parked, and its needs are all done: is it still waiting?"]
    );
    assert_eq!(why_of(&t, "Needs part 6"), Vec::<String>::new());
}

#[test]
fn a_resolved_flag_goes_and_the_check_writes_no_ask() {
    let t = Tools::new("gc-board");
    stale_waits(&t);
    assert_ne!(why_of(&t, "PR review has two checks"), Vec::<String>::new());
    fs::remove_file(
        t.path()
            .join("queue/later/refactor/pr-review-two-checks.json"),
    )
    .unwrap();
    assert_eq!(why_of(&t, "PR review has two checks"), Vec::<String>::new());
    assert_eq!(flags(&t).len(), 3);
    assert!(
        !t.path().join("state/groom.json").exists(),
        "the groom asks nothing: the check keeps no asks"
    );
}

#[test]
fn a_need_that_is_missing_or_cut_and_a_file_that_is_gone_are_flagged() {
    let t = Tools::new("gc-pairs");
    t.item(
        "done/app",
        "was-cut",
        json!({"cut": {"at": "2026-11-01 09:00", "why": "not wanted"}}),
    );
    t.item(
        "app",
        "needy",
        json!({"title": "Needy.", "needs": ["nobody", "was-cut"]}),
    );
    t.item("app", "nofile", json!({"title": "No file."}));
    fs::remove_file(t.path().join("queue/items/nofile.md")).unwrap();
    t.file("queue/items/orphan.md", "nobody lists me\n");
    t.file("queue/app/stray.item", "**Stray.**\n");
    let report = check(&t, &[], T0);
    assert_eq!(
        why_of(&t, "Needy"),
        ["needs nobody: no such item", "needs was-cut, which was cut"]
    );
    assert_eq!(
        why_of(&t, "No file"),
        ["its file items/nofile.md is missing"]
    );
    assert!(
        report.contains("queue/items/orphan.md: no item lists this file"),
        "{report}"
    );
    assert!(
        report.contains("queue/app/stray.item: a file with no .json beside it"),
        "{report}"
    );
}

#[test]
fn a_parked_reason_that_names_a_done_item_is_flagged() {
    let t = Tools::new("gc-waits");
    done(&t, "rust-switch");
    t.item("parked/refactor", "p", json!({"title": "Parked on a named item.", "parked": {"at": "2026-11-01 09:00", "why": "waits for rust-switch to land"}}));
    t.item("parked/refactor", "q", json!({"title": "Parked on a word.", "parked": {"at": "2026-11-01 09:00", "why": "waits for the maintainer"}}));
    check(&t, &[], T0);
    assert_eq!(
        why_of(&t, "Parked on a named item"),
        ["its reason names rust-switch, which is done"]
    );
    assert_eq!(why_of(&t, "Parked on a word"), Vec::<String>::new());
}

#[test]
fn a_file_or_folder_git_shows_deleted_is_flagged_and_one_still_there_is_not() {
    let t = Tools::new("gc-gone");
    repo_file(&t, "bin/old.py", "x\n");
    repo_file(&t, "bin/more.py", "x\n");
    repo_file(&t, "README.md", "x\n");
    commit_all(&t, "files");
    git(&t, &["rm", "-q", "-r", "bin"]);
    commit_all(&t, "the Python goes");
    worded(
        &t,
        "app",
        "gone",
        json!({"title": "Names deleted files."}),
        "Fix bin/old.py and the files in bin/ and README.md.",
    );
    worded(
        &t,
        "app",
        "fine",
        json!({"title": "Names a file there."}),
        "Only README.md and dev/queue.",
    );
    check(&t, &[], T0);
    assert_eq!(
        why_of(&t, "Names deleted files"),
        [
            "names a file git deleted: bin/",
            "names a file git deleted: bin/old.py"
        ]
    );
    assert_eq!(why_of(&t, "Names a file there"), Vec::<String>::new());
}

#[test]
fn a_tests_lane_flag_is_reported_but_not_given_to_the_sweep() {
    let t = Tools::new("gc-tests-flag");
    repo_file(&t, "bin/old.py", "x\n");
    commit_all(&t, "files");
    git(&t, &["rm", "-q", "-r", "bin"]);
    commit_all(&t, "the Python goes");
    worded(
        &t,
        "tests",
        "tg",
        json!({"title": "Tests lane names a deleted file."}),
        "Fix bin/old.py.",
    );
    worded(
        &t,
        "app",
        "ag",
        json!({"title": "App lane names a deleted file."}),
        "Fix bin/old.py.",
    );
    assert_eq!(
        why_of(&t, "Tests lane names a deleted file"),
        ["names a file git deleted: bin/old.py"]
    );
    let out: Value = serde_json::from_str(&check(&t, &["sweep"], T0)).unwrap();
    let prompt = out["prompt"].as_str().unwrap();
    assert!(prompt.contains("App lane names a deleted file"), "{prompt}");
    assert!(
        !prompt.contains("Tests lane names a deleted file"),
        "{prompt}"
    );
}

#[test]
fn a_decisions_quote_that_matches_no_title_is_flagged_and_a_shortened_title_is_not() {
    let t = Tools::new("gc-quotes");
    repo_file(&t, "DECISIONS.md", "- **[Shipping waits for the tests only on main.](decisions/shipping-waits.md)** — 2026-10-27\n- **[Then (2026-10-27) the state machine, step 5.](decisions/then-the-state-machine.md)** — 2026-10-27\n- **[Page tests are parked as a whole.](decisions/page-tests.md)** — 2026-10-27\n");
    for (id, text) in [
        ("q1", "DECISIONS \"Shipping never waits for tests\""),
        ("q2", "DECISIONS \"Then (2026-10-27), state machine step 5\""),
        ("q3", "DECISIONS \"Page tests are parked\" and DECISIONS.md \"Shipping waits for the tests\"."),
    ] {
        worded(&t, "app", id, json!({"title": format!("Quote {id}.")}), text);
    }
    check(&t, &[], T0);
    assert_eq!(
        why_of(&t, "Quote q1"),
        ["a DECISIONS quote that is no heading: Shipping never waits for tests"]
    );
    assert_eq!(why_of(&t, "Quote q2").len(), 1);
    assert_eq!(why_of(&t, "Quote q3"), Vec::<String>::new());
}

#[test]
fn twins_and_a_later_item_with_no_valuable_line_are_flagged() {
    let t = Tools::new("gc-twins");
    repo_file(&t, "a.rs", "x\n");
    repo_file(&t, "b.rs", "x\n");
    commit_all(&t, "files");
    done(&t, "shipped");
    t.item(
        "refactor",
        "one",
        json!({"title": "Same words.", "queued": "2026-11-01 09:00"}),
    );
    t.item(
        "refactor",
        "two",
        json!({"title": "Same  words", "queued": "2026-11-02 09:00"}),
    );
    worded(
        &t,
        "app",
        "f1",
        json!({"title": "First one on files.", "queued": "2026-11-01 09:00"}),
        "Touch a.rs and b.rs.",
    );
    worded(
        &t,
        "app",
        "f2",
        json!({"title": "Second one on files.", "queued": "2026-11-02 09:00"}),
        "Touch b.rs and a.rs.",
    );
    t.item("refactor", "again", json!({"title": "Title of shipped."}));
    t.item("later/app", "bare", json!({"title": "Later bare."}));
    t.item(
        "later/app",
        "kept",
        json!({"title": "Later kept.", "valuable": "a good idea"}),
    );
    check(&t, &[], T0);
    assert_eq!(why_of(&t, "Same words"), Vec::<String>::new());
    assert_eq!(why_of(&t, "Same  words"), ["same title as Same words"]);
    assert_eq!(
        why_of(&t, "Second one on files"),
        ["same files as First one on files: a.rs, b.rs"]
    );
    assert_eq!(
        why_of(&t, "Title of shipped"),
        ["same title as the done item shipped"]
    );
    assert_eq!(
        why_of(&t, "Later bare"),
        ["in later without a Valuable line"]
    );
    assert_eq!(why_of(&t, "Later kept"), Vec::<String>::new());
}

#[test]
fn the_tick_checks_once_an_hour_and_when_the_queue_changed() {
    let t = Tools::new("gc-tick");
    stale_waits(&t);
    assert!(check(&t, &["tick"], T0).contains("4 flagged"));
    assert_eq!(
        check(&t, &["tick"], T0 + 600),
        "",
        "a minute-by-minute watchdog asks nothing within the hour"
    );
    t.item("refactor", "new", json!({"title": "A new item."}));
    assert!(
        check(&t, &["tick"], T0 + 700).contains("4 flagged"),
        "an add is a change"
    );
    assert_eq!(check(&t, &["tick"], T0 + 800), "");
    assert!(
        check(&t, &["tick"], T0 + 700 + 3601).contains("flagged"),
        "an hour later it looks again"
    );
    assert!(fs::read_to_string(t.path().join("state/queue.log"))
        .unwrap()
        .contains("groom: code check, 4 flagged"));
}

#[test]
fn a_weekly_sweep_is_due_first_and_then_every_seven_days_and_lists_every_live_item() {
    let t = Tools::new("gc-weekly");
    t.item("refactor", "r", json!({"title": "A rust one."}));
    t.item("app", "a", json!({"title": "An app one."}));
    t.item("tests", "t", json!({"title": "A tests one."}));
    t.item(
        "later/tools",
        "l",
        json!({"title": "A later tools one.", "valuable": "v"}),
    );
    assert!(check(&t, &["tick"], T0).ends_with("sweep due: weekly"));
    let out: Value = serde_json::from_str(&check(&t, &["sweep"], T0)).unwrap();
    assert_eq!(
        (out["kind"].as_str(), out["count"].as_u64()),
        (Some("weekly"), Some(3))
    );
    let prompt = out["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("refactor · queued · A rust one."),
        "{prompt}"
    );
    assert!(
        prompt.contains("tools · later · A later tools one."),
        "{prompt}"
    );
    assert!(!prompt.contains("A tests one."));
    assert!(prompt.contains("groom cut <list>") && prompt.ends_with("FAILED groom · <why>."));
    assert!(
        !prompt.contains("groom ask") && prompt.contains("ask nobody"),
        "the sweep asks nothing: {prompt}"
    );
    assert_eq!(
        check(&t, &["sweep"], T0 + 10),
        "",
        "marked as begun: not twice"
    );
    assert_eq!(check(&t, &["sweep"], T0 + 3 * DAY), "");
    let again: Value = serde_json::from_str(&check(&t, &["sweep"], T0 + 7 * DAY)).unwrap();
    assert_eq!(again["kind"], "weekly");
}

const RECORD: &str = "state/groom-check.json";

fn with_broken_record(name: &str) -> Tools {
    let t = Tools::new(name);
    t.item("refactor", "r", json!({"title": "A rust one."}));
    t.item("app", "a", json!({"title": "An app one."}));
    t.item("tests", "t", json!({"title": "A tests one."}));
    t.item(
        "later/tools",
        "l",
        json!({"title": "A later tools one.", "valuable": "v"}),
    );
    t.file(RECORD, "{");
    t
}

fn stops_and_keeps_the_record(t: &Tools, w: &[&str]) {
    let said = run_at(t.path(), &args(w), T0).unwrap_err().to_string();
    assert!(said.contains("groom-check.json"), "{w:?}: {said}");
    assert_eq!(fs::read_to_string(t.path().join(RECORD)).unwrap(), "{");
}

#[test]
fn a_record_that_does_not_parse_starts_no_sweep_and_is_kept() {
    let t = with_broken_record("gc-broken-sweep");
    stops_and_keeps_the_record(&t, &["sweep"]);
}

#[test]
fn a_tick_over_a_record_that_does_not_parse_says_no_sweep_is_due_and_keeps_it() {
    let t = with_broken_record("gc-broken-tick");
    stops_and_keeps_the_record(&t, &["tick"]);
}

#[test]
fn a_sweep_asked_for_by_hand_keeps_a_record_that_does_not_parse() {
    let t = with_broken_record("gc-broken-now");
    stops_and_keeps_the_record(&t, &["sweep", "--now"]);
}

#[test]
fn the_code_check_alone_keeps_a_record_that_does_not_parse() {
    let t = with_broken_record("gc-broken-check");
    stops_and_keeps_the_record(&t, &[]);
}

#[test]
fn a_record_that_is_no_object_or_cannot_be_opened_is_not_an_empty_one() {
    let t = with_broken_record("gc-broken-kinds");
    let said = || {
        run_at(t.path(), &args(&["sweep"]), T0)
            .unwrap_err()
            .to_string()
    };
    t.file(RECORD, "[]");
    let why = said();
    assert!(
        why.starts_with("state/groom-check.json does not parse"),
        "{why}"
    );
    fs::remove_file(t.path().join(RECORD)).unwrap();
    fs::create_dir(t.path().join(RECORD)).unwrap();
    let why = said();
    assert!(why.starts_with("state/groom-check.json: "), "{why}");
}

#[test]
fn a_tick_over_a_record_that_does_not_parse_still_tends_and_logs_why_once() {
    let t = with_broken_record("gc-broken-tend");
    fake_queue(&t);
    done(&t, "python-goes");
    t.item(
        "later/tools",
        "devtools-rust",
        json!({"title": "The dev tools move to Rust.", "needs": ["python-goes"], "valuable": "v"}),
    );
    for look in 0..2 {
        assert!(tick_at(t.path(), &all_up(), T0 + 60 * look).is_err());
        assert_eq!(
            calls(&t),
            ["the groom|queuedir queue-it tools devtools-rust"],
            "look {look}"
        );
    }
    assert_eq!(fs::read_to_string(t.path().join(RECORD)).unwrap(), "{");
    let log = fs::read_to_string(t.path().join("state/queue.log")).unwrap();
    let why: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("state/groom-check.json does not parse: "))
        .collect();
    assert_eq!(why.len(), 1, "{log}");
}

#[test]
fn a_daily_sweep_needs_a_day_and_a_new_decision_or_a_new_flag_and_reads_the_short_list() {
    let t = Tools::new("gc-daily");
    repo_file(&t, "DECISIONS.md", "- **Old decision stays.** Text.\n");
    t.item(
        "app",
        "old",
        json!({"title": "Old one.", "queued": "2026-10-01 09:00"}),
    );
    check(&t, &["sweep"], T0);
    assert_eq!(
        check(&t, &["sweep"], T0 + 2 * DAY),
        "",
        "nothing new: no sweep"
    );
    repo_file(&t, "DECISIONS.md", "- **Old decision stays.** Text.\n- **Deleting queued items needs the maintainer.** Text.\n");
    worded(
        &t,
        "app",
        "mentions",
        json!({"title": "Deleting queued items by hand.", "queued": "2026-10-02 09:00"}),
        "Deleting stuff the maintainer decides.",
    );
    t.item(
        "app",
        "unrelated",
        json!({"title": "Unrelated one.", "queued": "2026-10-02 09:00"}),
    );
    assert_eq!(
        check(&t, &["sweep"], T0 + 100),
        "",
        "a new decision, but the last sweep was minutes ago"
    );
    t.item(
        "app",
        "added",
        json!({"title": "Added after the sweep.", "queued": "2026-11-20 09:00"}),
    );
    let out: Value = serde_json::from_str(&check(&t, &["sweep"], T0 + 2 * DAY)).unwrap();
    assert_eq!(out["kind"], "daily");
    let prompt = out["prompt"].as_str().unwrap();
    assert!(
        prompt.contains("Deleting queued items by hand.")
            && prompt.contains("Added after the sweep."),
        "{prompt}"
    );
    assert!(
        !prompt.contains("Unrelated one.") && !prompt.contains("Old one."),
        "{prompt}"
    );
    assert!(prompt.contains("- Deleting queued items needs the maintainer."));
    assert_eq!(
        check(&t, &["sweep"], T0 + 4 * DAY),
        "",
        "the decisions are seen now"
    );
}

#[test]
fn a_new_flag_alone_brings_a_daily_sweep_once() {
    let t = Tools::new("gc-flag");
    t.item("app", "a", json!({"title": "Fine one."}));
    check(&t, &["sweep"], T0);
    t.item("later/app", "bare", json!({"title": "Later bare."}));
    let out: Value = serde_json::from_str(&check(&t, &["sweep"], T0 + 2 * DAY)).unwrap();
    assert_eq!(
        (out["kind"].as_str(), out["count"].as_u64()),
        (Some("daily"), Some(1))
    );
    assert!(out["prompt"]
        .as_str()
        .unwrap()
        .contains("queue · Later bare: in later without a Valuable line"));
    assert_eq!(
        check(&t, &["sweep"], T0 + 4 * DAY),
        "",
        "the same flag does not bring it again"
    );
}

#[test]
fn an_add_that_the_code_finds_nothing_about_is_clean() {
    let t = Tools::new("gc-clean");
    repo_file(&t, "a.rs", "x\n");
    repo_file(&t, "b.rs", "x\n");
    commit_all(&t, "files");
    worded(
        &t,
        "refactor",
        "plain",
        json!({"title": "Plain add.", "kind": "bug"}),
        "Fix the thing in a.rs.",
    );
    worded(
        &t,
        "app",
        "other",
        json!({"title": "Other.", "kind": "bug"}),
        "Also a.rs.",
    );
    t.item(
        "refactor",
        "alone",
        json!({"title": "Alone.", "kind": "bug"}),
    );
    assert_eq!(check(&t, &["add", "Alone."], T0), "clean");
    assert_eq!(
        check(&t, &["add", "Plain add."], T0),
        "not clean: Plain add.: shares a file with Other."
    );
    t.item(
        "refactor",
        "docs",
        json!({"title": "Words.", "kind": "docs"}),
    );
    t.item(
        "refactor",
        "big",
        json!({"title": "Big.", "kind": "bug", "size": "XL"}),
    );
    t.item(
        "refactor",
        "move",
        json!({"title": "Move-out: x.", "kind": "bug"}),
    );
    t.item(
        "refactor",
        "weird",
        json!({"title": "Odd kind.", "kind": "wobble"}),
    );
    for title in ["Words.", "Big.", "Move-out: x.", "Odd kind."] {
        assert!(
            check(&t, &["add", title], T0).starts_with("not clean: "),
            "{title}"
        );
    }
    assert!(
        check(&t, &["add", "Alone.", "Not here."], T0).contains("Not here.: not in a queue folder"),
        "an item not in a folder wants the model"
    );
    t.item(
        "refactor",
        "needy",
        json!({"title": "Needy.", "kind": "bug", "needs": ["nobody"]}),
    );
    assert!(check(&t, &["add", "Needy."], T0).contains("the code check flags it"));
}

#[test]
fn a_wrong_call_says_how_to_call_it_and_the_help_lists_the_command() {
    let t = Tools::new("gc-usage");
    for wrong in [&["add"][..], &["nope"]] {
        let why = run_at(t.path(), &args(wrong), T0).unwrap_err();
        assert!(matches!(why, Error::Usage(_)), "{why:?}");
        assert!(why.to_string().starts_with("usage:"));
    }
    let _ = Path::new("");
}

#[test]
fn a_sweep_asked_for_now_runs_though_none_is_due_and_is_marked_like_the_due_one() {
    let t = Tools::new("gc-now");
    t.item("app", "a", json!({"title": "An app one."}));
    check(&t, &["sweep"], T0);
    assert_eq!(check(&t, &["sweep"], T0 + 100), "", "none is due");
    let out: Value = serde_json::from_str(&check(&t, &["sweep", "--now"], T0 + 100)).unwrap();
    assert_eq!(
        (out["kind"].as_str(), out["count"].as_u64()),
        (Some("weekly"), Some(1)),
        "every live item"
    );
    assert_eq!(
        check(&t, &["sweep"], T0 + 200),
        "",
        "begun: the due check does not start it again"
    );
    let later = run_at(t.path(), &args(&["sweep", "--later"]), T0).unwrap_err();
    assert!(matches!(later, Error::Usage(_)), "{later:?}");
    assert!(later.to_string().starts_with("usage:"));
}

#[test]
fn the_sweep_session_starts_once_in_a_tmux_session_of_its_own_with_the_sweep_asked_for_now() {
    use prw_dev::cmds::groomcheck::start_with;
    let t = Tools::new("gc-start");
    let started = std::cell::RefCell::new(vec![]);
    let spawn = |name: &str, command: &str| {
        started
            .borrow_mut()
            .push((name.to_string(), command.to_string()));
        Ok(())
    };
    assert_eq!(
        start_with(t.path(), |_| true, spawn).unwrap(),
        "a sweep already runs"
    );
    assert!(started.borrow().is_empty(), "never a second");
    start_with(t.path(), |_| false, spawn).unwrap();
    let want = format!(
        "PRW_GROOM_NOW=1 {}/board-window/target/release/prw-dev run groom sweep",
        t.path().display()
    );
    assert_eq!(
        *started.borrow(),
        [("pr-watch-groom-sweep".to_string(), want)]
    );
}

fn write_queue(t: &Tools, body: &str) {
    let sh = t.path().join("board-window/target/release/prw-dev");
    fs::create_dir_all(sh.parent().unwrap()).unwrap();
    fs::write(
        &sh,
        format!("#!/bin/bash\n[ \"$1\" = run ] || exit 9\nshift\n{body}\n"),
    )
    .unwrap();
    fs::set_permissions(&sh, fs::Permissions::from_mode(0o755)).unwrap();
}

fn fake_queue(t: &Tools) {
    write_queue(t, "echo \"$QUEUE_BY|$*\" >> \"$PR_WATCH_TOOLS/calls.txt\"");
}

fn failing_queue(t: &Tools, why: &str) {
    write_queue(t, &format!("echo \"{why}\" >&2\nexit 1"));
}

fn calls(t: &Tools) -> Vec<String> {
    let text = fs::read_to_string(t.path().join("calls.txt")).unwrap_or_default();
    let _ = fs::remove_file(t.path().join("calls.txt"));
    text.lines().map(str::to_string).collect()
}

fn all_up() -> HashSet<String> {
    [
        "pr-watch-queue",
        "pr-watch-bugs",
        "pr-watch-testfix",
        "pr-watch-tools-runner",
        "pr-watch-refactor",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

#[test]
fn tend_brings_back_a_later_or_parked_item_whose_needs_are_all_done() {
    let t = Tools::new("gc-tend-back");
    fake_queue(&t);
    done(&t, "python-goes");
    t.item("refactor", "queued-one", json!({"title": "Queued one."}));
    t.item(
        "later/tools",
        "devtools-rust",
        json!({"title": "The dev tools move to Rust.", "needs": ["python-goes"], "valuable": "v"}),
    );
    t.item("parked/refactor", "rust-session-screen", json!({"title": "The page watches a session.", "needs": ["python-goes"], "parked": {"at": "2026-11-01 09:00", "why": "w"}}));
    t.item(
        "later/refactor",
        "still-waits",
        json!({"title": "Still waits.", "needs": ["queued-one"], "valuable": "v"}),
    );
    t.item(
        "later/refactor",
        "no-needs",
        json!({"title": "No needs.", "valuable": "v"}),
    );
    let out = tend_at(t.path(), &all_up(), T0).unwrap();
    assert_eq!(
        calls(&t),
        [
            "the groom|queuedir queue-it tools devtools-rust",
            "the groom|queuedir unpark refactor rust-session-screen",
        ]
    );
    assert!(
        out.contains(
            "groom moved: The dev tools move to Rust: later → queued, its needs are all done"
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "groom moved: The page watches a session: parked → queued, its needs are all done"
        ),
        "{out}"
    );
}

#[test]
fn tend_fills_a_lane_only_up_to_five_and_a_bug_goes_first() {
    let t = Tools::new("gc-tend-cap");
    fake_queue(&t);
    done(&t, "python-goes");
    for i in 1..=4 {
        t.item(
            "app",
            &format!("q{i}"),
            json!({"title": format!("Queued {i}.")}),
        );
    }
    t.item("later/app", "feat-one", json!({"title": "Feature one.", "kind": "feature", "needs": ["python-goes"], "valuable": "v"}));
    t.item(
        "later/app",
        "bug-one",
        json!({"title": "Bug one.", "kind": "bug", "needs": ["python-goes"], "valuable": "v"}),
    );
    tend_at(t.path(), &all_up(), T0).unwrap();
    assert_eq!(calls(&t), ["the groom|queuedir queue-it app bug-one"]);
}

#[test]
fn tend_starts_a_runner_that_is_down_while_its_lane_holds_an_item() {
    let t = Tools::new("gc-tend-start");
    fake_queue(&t);
    t.item("refactor", "r1", json!({"title": "Rust one."}));
    let out = tend_at(t.path(), &HashSet::new(), T0).unwrap();
    assert_eq!(calls(&t), ["the groom|start-refactor"]);
    assert_eq!(
        out,
        "groom started: pr-watch-refactor: its lane holds 1 items"
    );
    let up: HashSet<String> = ["pr-watch-refactor".to_string()].into_iter().collect();
    assert_eq!(tend_at(t.path(), &up, T0).unwrap(), "");
    assert_eq!(calls(&t), Vec::<String>::new());
    t.file("state/.restart-pr-watch-refactor", "");
    assert_eq!(tend_at(t.path(), &HashSet::new(), T0).unwrap(), "");
    assert_eq!(calls(&t), Vec::<String>::new());
}

#[test]
fn tend_starts_no_runner_you_stopped_paused_or_turned_off() {
    for (i, (rel, content)) in [
        ("state/STOPPED", "2026-11-06T10:00:00 now\n".to_string()),
        (
            "state/holds.json",
            json!({"paused": {"all": "2026-11-06T10:00:00"}}).to_string(),
        ),
        (
            "state/holds.json",
            json!({"paused": {"refactor": "2026-11-06T10:00:00"}}).to_string(),
        ),
        (
            "state/holds.json",
            json!({"stopped": {"refactor": {"why": ""}}}).to_string(),
        ),
        (
            "state/holds.json",
            json!({"waiting": {"refactor": "switched off: start turns it on"}}).to_string(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let t = Tools::new(&format!("gc-tend-held-{i}"));
        fake_queue(&t);
        t.item("refactor", "r1", json!({"title": "Rust one."}));
        t.file(rel, &content);
        assert_eq!(
            tend_at(t.path(), &HashSet::new(), T0).unwrap(),
            "",
            "case {i}"
        );
        assert!(calls(&t).is_empty(), "case {i}");
    }
}

#[test]
fn a_move_that_fails_is_said_in_queue_log_and_in_the_report() {
    let t = Tools::new("gc-tend-fail");
    failing_queue(&t, "queue branch locked\nmore words");
    done(&t, "python-goes");
    t.item(
        "later/tools",
        "devtools-rust",
        json!({"title": "The dev tools move to Rust.", "needs": ["python-goes"], "valuable": "v"}),
    );
    let out = tend_at(t.path(), &all_up(), T0).unwrap();
    assert_eq!(
        out,
        "groom could not: The dev tools move to Rust: queue branch locked"
    );
    let log = fs::read_to_string(t.path().join("state/queue.log")).unwrap();
    assert!(
        log.contains("groom could not: The dev tools move to Rust: queue branch locked"),
        "{log}"
    );
}

#[test]
fn the_tick_starts_a_runner_that_went_down_within_the_hour_and_tells_it() {
    let t = Tools::new("gc-tick-start");
    fake_queue(&t);
    t.item("refactor", "r1", json!({"title": "Rust one."}));
    assert!(tick_at(t.path(), &all_up(), T0)
        .unwrap()
        .contains("flagged"));
    assert_eq!(calls(&t), Vec::<String>::new());
    assert_eq!(
        tick_at(t.path(), &all_up(), T0 + 60).unwrap(),
        "",
        "all up and nothing changed: nothing said"
    );
    let out = tick_at(t.path(), &HashSet::new(), T0 + 120).unwrap();
    assert_eq!(
        out,
        "groom started: pr-watch-refactor: its lane holds 1 items"
    );
    assert_eq!(calls(&t), ["the groom|start-refactor"]);
}

#[test]
fn a_tick_that_moves_an_item_saves_its_last_move() {
    let t = Tools::new("gc-tick-last");
    fake_queue(&t);
    t.item("refactor", "r1", json!({"title": "Rust one."}));
    tick_at(t.path(), &all_up(), T0).unwrap();
    let saved = |t: &Tools| -> Value {
        serde_json::from_str(&fs::read_to_string(t.path().join("state/groom-check.json")).unwrap())
            .unwrap()
    };
    assert_eq!(saved(&t)["last"], Value::Null);
    tick_at(t.path(), &HashSet::new(), T0 + 120).unwrap();
    assert_eq!(
        saved(&t)["last"],
        json!({"at": T0 + 120, "line": "groom started: pr-watch-refactor: its lane holds 1 items"})
    );
}

#[test]
fn the_tick_brings_back_a_freed_item_at_once_and_looks_again_after_it() {
    let t = Tools::new("gc-tick-back");
    fake_queue(&t);
    t.item("refactor", "r1", json!({"title": "Rust one."}));
    tick_at(t.path(), &all_up(), T0).unwrap();
    done(&t, "python-goes");
    t.item(
        "later/tools",
        "devtools-rust",
        json!({"title": "The dev tools move to Rust.", "needs": ["python-goes"], "valuable": "v"}),
    );
    let out = tick_at(t.path(), &all_up(), T0 + 60).unwrap();
    assert!(
        out.contains("groom moved: The dev tools move to Rust: later → queued"),
        "{out}"
    );
    assert!(
        out.contains("flagged"),
        "the move is a queue change: the checks look again: {out}"
    );
}

#[test]
fn a_tend_that_failed_is_not_tried_again_within_the_hour_unless_the_queue_changed() {
    let t = Tools::new("gc-tick-fail");
    failing_queue(&t, "queue branch locked");
    t.item("refactor", "r1", json!({"title": "Rust one."}));
    let first = tick_at(t.path(), &HashSet::new(), T0).unwrap();
    assert!(
        first.contains("groom could not: start-refactor: queue branch locked"),
        "{first}"
    );
    assert_eq!(
        tick_at(t.path(), &HashSet::new(), T0 + 60).unwrap(),
        "",
        "not again, not said again"
    );
    t.item("refactor", "r2", json!({"title": "Rust two."}));
    assert!(
        tick_at(t.path(), &HashSet::new(), T0 + 120)
            .unwrap()
            .contains("groom could not"),
        "a changed queue tries again"
    );
    assert!(
        tick_at(t.path(), &HashSet::new(), T0 + 120 + 3601)
            .unwrap()
            .contains("groom could not"),
        "and an hour later"
    );
}

fn kind_of(out: &str) -> Option<String> {
    serde_json::from_str::<Value>(out)
        .ok()
        .and_then(|v| v["kind"].as_str().map(str::to_string))
}

#[test]
fn a_refill_is_due_when_a_lane_runs_short_at_most_twice_a_day_and_only_after_a_change() {
    let t = Tools::new("gc-refill");
    t.item("refactor", "r1", json!({"title": "Rust one."}));
    t.item(
        "later/refactor",
        "l1",
        json!({"title": "Later one.", "valuable": "v"}),
    );
    assert_eq!(
        kind_of(&check(&t, &["sweep"], T0)).as_deref(),
        Some("weekly"),
        "the weekly one first"
    );
    assert_eq!(
        check(&t, &["sweep"], T0 + 100),
        "",
        "the weekly sweep saw the short lane: no refill for the same state"
    );
    t.item(
        "later/refactor",
        "l2",
        json!({"title": "Later two.", "valuable": "v"}),
    );
    assert!(
        check(&t, &["tick"], T0 + 200).ends_with("sweep due: refill"),
        "a change in a short lane"
    );
    let out = check(&t, &["sweep"], T0 + 200);
    assert_eq!(kind_of(&out).as_deref(), Some("refill"));
    let prompt = serde_json::from_str::<Value>(&out).unwrap()["prompt"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        prompt.contains("Later two.") && !prompt.contains("Rust one."),
        "only later and parked items: {prompt}"
    );
    assert_eq!(check(&t, &["sweep"], T0 + 300), "", "no change since");
    t.item(
        "later/refactor",
        "l3",
        json!({"title": "Later three.", "valuable": "v"}),
    );
    assert_eq!(
        kind_of(&check(&t, &["sweep"], T0 + 400)).as_deref(),
        Some("refill"),
        "the second of the day"
    );
    t.item(
        "later/refactor",
        "l4",
        json!({"title": "Later four.", "valuable": "v"}),
    );
    assert_eq!(check(&t, &["sweep"], T0 + 500), "", "a third one waits");
    assert_eq!(
        kind_of(&check(&t, &["sweep"], T0 + DAY + 300)).as_deref(),
        Some("refill"),
        "a day after the first"
    );
    let state = fs::read_to_string(t.path().join("state/groom-check.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&state).unwrap()["daily"],
        T0,
        "a refill leaves the daily time alone"
    );
}

#[test]
fn no_refill_when_every_lane_holds_three_items_or_has_nothing_to_give() {
    let t = Tools::new("gc-refill-none");
    for i in 0..3 {
        t.item("refactor", &format!("r{i}"), json!({}));
    }
    t.item(
        "later/refactor",
        "l1",
        json!({"title": "Later one.", "valuable": "v"}),
    );
    t.item("bugs", "b1", json!({}));
    check(&t, &["sweep"], T0);
    t.item(
        "later/refactor",
        "l2",
        json!({"title": "Later two.", "valuable": "v"}),
    );
    t.item("tests", "x", json!({}));
    t.item("later/tests", "y", json!({"valuable": "v"}));
    assert_eq!(
        check(&t, &["sweep"], T0 + 100),
        "",
        "bugs is short but has nothing later; tests is not a lane of the sweep"
    );
}

#[test]
fn every_sweep_carries_the_digest_of_later_and_parked_items_and_the_lane_counts() {
    let t = Tools::new("gc-digest");
    let ten_days_ago = jiff::Timestamp::from_second(T0 - 10 * DAY)
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%Y-%m-%d %H:%M")
        .to_string();
    done(&t, "d1");
    t.item("refactor", "q1", json!({"title": "Queued one."}));
    t.item("refactor", "live-need", json!({"title": "A live need."}));
    t.item(
        "later/refactor",
        "l1",
        json!({"title": "Later one.", "size": "M", "kind": "bug", "queued": ten_days_ago,
        "needs": ["d1", "live-need", "nowhere"], "valuable": "after the port"}),
    );
    t.file("queue/parked/bugs/p1.json", &json!({"id": "p1", "title": "Parked one.", "size": "S", "kind": "feature", "lane": "bugs", "content": ["items/p1.md"],
        "parked": {"at": "2026-11-01 09:00", "why": "a question to the maintainer"}}).to_string());
    t.file("queue/items/p1.md", "Why: p1 text.\n");
    t.item(
        "later/tests",
        "tl",
        json!({"title": "Tests later.", "valuable": "v"}),
    );
    let out: Value = serde_json::from_str(&check(&t, &["sweep"], T0)).unwrap();
    let prompt = out["prompt"].as_str().unwrap();
    let line = prompt.lines().find(|l| l.contains("Later one.")).unwrap();
    assert!(line.starts_with("- refactor · later · Later one. · M bug · 10d · needs: d1 (done), live-need (live), nowhere (missing) · valuable: after the port · items/l1.md"), "{line}");
    let parked = prompt.lines().find(|l| l.contains("Parked one.")).unwrap();
    assert!(
        parked.starts_with("- bugs · parked · Parked one. · S feature · ")
            && parked.contains(" · ? · ")
            && parked
                .contains(" · needs: none · parked: a question to the maintainer · items/p1.md"),
        "{parked}"
    );
    assert!(
        prompt.contains("Lanes now: queue 0 · bugs 0 · tools 0 · refactor 2 queued"),
        "{prompt}"
    );
    assert!(
        !prompt.contains("Tests later."),
        "the tests lane is not the sweep's"
    );
    assert!(
        prompt.contains("groom move")
            && prompt.contains("groom words")
            && !prompt.contains("never reorder"),
        "{prompt}"
    );
}

#[test]
fn due_needs_news_and_24_h_since_the_last_sweep() {
    let seen = Seen {
        daily: T0,
        full: T0,
        ..Default::default()
    };
    assert_eq!(
        due(T0 + DAY - 3600, &seen, 1, 0, None),
        None,
        "news, but under 24 h"
    );
    assert_eq!(due(T0 + DAY, &seen, 1, 0, None), Some(Sweep::Daily));
    assert_eq!(
        due(T0 + DAY, &seen, 0, 1, None),
        Some(Sweep::Daily),
        "a new flag is news too"
    );
    assert_eq!(due(T0 + DAY, &seen, 0, 0, None), None, "a day with no news");
}

#[test]
fn due_is_weekly_7_days_after_the_full_sweep_at_any_hour() {
    let seen = Seen {
        daily: T0,
        full: T0,
        ..Default::default()
    };
    assert_eq!(due(T0 + WEEK, &seen, 0, 0, None), Some(Sweep::Weekly));
    assert_eq!(
        due(T0 + WEEK - 1, &seen, 0, 0, None),
        None,
        "no news, not yet a week"
    );
    assert_eq!(
        due(T0, &Seen::default(), 0, 0, None),
        Some(Sweep::Weekly),
        "never swept"
    );
}

fn log_line(t: &Tools, ago: i64, line: &str) {
    let at = jiff::Timestamp::from_second(T0 - ago)
        .unwrap()
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%Y-%m-%d %H:%M")
        .to_string();
    let file = t.path().join("state/queue.log");
    let old = fs::read_to_string(&file).unwrap_or_default();
    t.file("state/queue.log", &format!("{old}{at} {line}\n"));
}

const GUARD: &str = "Guard tests hold the code's shape.";
const SEVEN_FORTY: i64 = 7 * 3600 + 40 * 60;

fn chain(name: &str) -> Tools {
    let t = Tools::new(name);
    t.item("tools", "code-shape-guard", json!({"title": GUARD}));
    t.item(
        "tools",
        "devtools-rust",
        json!({"title": "The dev tools move to Rust."}),
    );
    t.item(
        "refactor",
        "github-owner",
        json!({"title": "GitHub owner.", "needs": ["code-shape-guard"]}),
    );
    t.item(
        "refactor",
        "kind-in-core",
        json!({"title": "Kind in core.", "needs": ["github-owner"]}),
    );
    for i in 1..=18 {
        t.item(
            "refactor",
            &format!("r{i}"),
            json!({"title": format!("R{i}."), "needs": ["kind-in-core"]}),
        );
    }
    log_line(
        &t,
        SEVEN_FORTY,
        "queue folder: refactor: Some old one.: queued → done (done 37bdb12) by the runner",
    );
    t
}

#[test]
fn a_lane_whose_items_all_wait_names_the_head_of_their_chain() {
    let t = chain("gc-stuck-flag");
    let f = flags(&t);
    assert!(
        f.contains(&(
            "refactor".into(),
            "the lane".into(),
            "20 queued, none can build; the head is tools code-shape-guard".into()
        )),
        "{f:?}"
    );
    assert!(!f.iter().any(|f| f.0 == "tools"), "{f:?}");
    assert!(check(&t, &[], T0).contains("refactor 7 h 40 min"));
}

#[test]
fn tend_sets_the_head_high_once_and_leaves_the_maintainers() {
    let t = chain("gc-stuck-pin");
    fake_queue(&t);
    let why = "refactor: 20 queued, none can build, 7 h 40 min idle";
    let out = tend_at(t.path(), &all_up(), T0).unwrap();
    assert_eq!(calls(&t), ["watchdog|priority tools code-shape-guard high"]);
    assert_eq!(
        out,
        format!("groom moved: Guard tests hold the code's shape: high; {why}")
    );
    t.priority("tools", "code-shape-guard", "high");
    assert_eq!(tend_at(t.path(), &all_up(), T0).unwrap(), "");
    assert_eq!(calls(&t), Vec::<String>::new());
    let yours = chain("gc-stuck-yours");
    fake_queue(&yours);
    let head = yours.path().join("queue/tools/code-shape-guard.json");
    let mut item: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&head).unwrap()).unwrap();
    item["priority_by"] = "maintainer".into();
    fs::write(head, item.to_string()).unwrap();
    assert_eq!(tend_at(yours.path(), &all_up(), T0).unwrap(), "");
    assert_eq!(calls(&yours), Vec::<String>::new());
    let b = chain("gc-stuck-built");
    fake_queue(&b);
    log_line(&b, 60, &format!("[tools] start: {GUARD}"));
    assert_eq!(tend_at(b.path(), &all_up(), T0).unwrap(), "");
    assert_eq!(calls(&b), Vec::<String>::new());
}

#[test]
fn a_lane_idle_3_h_with_ready_items_is_flagged_unless_a_hold_says_why() {
    let idle = |t: &Tools| {
        flags(t)
            .into_iter()
            .any(|f| f.0 == "tools" && f.2.starts_with("finished nothing in 3 h"))
    };
    let t = Tools::new("gc-idle");
    t.item("tools", "a", json!({"title": "Tools one."}));
    log_line(
        &t,
        3 * 3600 + 10 * 60,
        "queue folder: tools: Old.: queued → done (done 1234567) by the runner",
    );
    assert!(idle(&t));
    t.file(
        "state/holds.json",
        &json!({"waiting": {"tools": "paused by the usage gate; room about 14:00"}}).to_string(),
    );
    assert!(!idle(&t));
    assert!(check(&t, &[], T0).contains("held: paused by the usage gate; room about 14:00"));
    let a = Tools::new("gc-idle-app");
    a.item("app", "x", json!({"title": "App one."}));
    log_line(
        &a,
        6 * 3600,
        "queue folder: app: Old.: queued → done (done 1234567) by the runner",
    );
    a.file(
        "state/holds.json",
        &json!({"waiting": {"app": "waits: 18 bugs queued"}}).to_string(),
    );
    assert!(check(&a, &[], T0).contains("held: waits: 18 bugs queued"));
    let b = Tools::new("gc-idle-built");
    b.item("tools", "a", json!({"title": "Tools one."}));
    log_line(
        &b,
        4 * 3600,
        "queue folder: tools: Old.: queued → done (done 1234567) by the runner",
    );
    log_line(&b, 30 * 60, "[tools] start: Tools one.");
    assert!(!idle(&b));
    assert!(check(&b, &[], T0).contains("builds Tools one since "));
}

#[test]
fn the_titles_of_the_index_are_the_bold_link_texts_and_of_a_plain_line_the_bold_words() {
    use prw_dev::cmds::groomcheck::world::titles_of;
    let index = "- **[Rule one (2026-11-09).](decisions/rule-one.md)** — 2026-11-09\n- **Plain two.** Body.\n- **[(Retired 2026-10-29) Old.](decisions/old.md)** — 2026-10-01\n";
    assert_eq!(
        titles_of(index),
        [
            "Rule one (2026-11-09).",
            "Plain two.",
            "(Retired 2026-10-29) Old."
        ]
    );
}

#[test]
fn a_lane_waiting_for_quota_room_or_at_a_pause_here_mark_is_not_flagged() {
    let idle_tools = |name: &str| {
        let t = Tools::new(name);
        t.item("tools", "a", json!({"title": "Tools one."}));
        log_line(
            &t,
            3 * 3600 + 10 * 60,
            "queue folder: tools: Old.: queued → done (done 1234567) by the runner",
        );
        t
    };
    let idle = |t: &Tools| {
        flags(t)
            .into_iter()
            .any(|f| f.0 == "tools" && f.2.starts_with("finished nothing in 3 h"))
    };
    let room = idle_tools("gc-idle-room");
    assert!(idle(&room));
    let mut s = prw_dev::standing::Standing::new(
        "tools",
        "tools",
        prw_dev::standing::Stage::Build,
        T0 - 30 * 60,
    );
    s.set_wait(prw_dev::standing::WaitWhy::Gate, None, T0 - 30 * 60);
    s.write(&room.path().join("state/standing-tools.json"))
        .unwrap();
    assert!(!idle(&room));
    s.pid = 999_999;
    s.write(&room.path().join("state/standing-tools.json"))
        .unwrap();
    assert!(idle(&room));
    let marked = idle_tools("gc-idle-mark");
    marked.file(
        "state/lane-tools.json",
        &json!({"pause-here": "x\n"}).to_string(),
    );
    assert!(!idle(&marked));
}
