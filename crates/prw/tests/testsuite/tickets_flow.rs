//! A ticket's step kept and moved on events, end to end: `prw` run as a program in the sandbox with the fake Jira, the
//! fake gh and the fake claude. Each check sends the ticket's whole picture (its PRs, Jira's status, its subtasks) to
//! its step: the last PR merged moves it to finishing and resumes its build session, a Jira Done or all PRs closed
//! ends it, a subtask's end starts its sibling once, and a state that waits for you reminds once. The tab's row reads
//! the kept step and the ticket's open PR, and a click that read an old version is refused.
use crate::common;

use common::jiraworld::issue;
use common::server::Server;
use common::ticketworld::{check, github, github_with, jira_of, kept, row, sub, world};
use common::World;
use serde_json::{json, Value};

/// `prw state move step <key> <event>`, by the sender the table lists.
fn step(w: &World, key: &str, event: &str) {
    let by = if event == "build_it" {
        "you"
    } else {
        "session:t"
    };
    let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
    assert_eq!(run.code, 0, "{event}: {}", run.err);
}

fn walk(w: &World, key: &str, events: &[&str]) {
    for event in events {
        step(w, key, event);
    }
}

const TO_PR: [&str; 5] = ["plan", "written", "build_it", "test", "pr_opened"];

fn one_task(status: (&str, &str)) -> Vec<Value> {
    vec![issue(
        "API-2",
        "Add the thing",
        "Task",
        status,
        Some("active"),
    )]
}

#[test]
fn the_last_pr_merged_moves_the_ticket_to_finishing_and_tells_its_build_session() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    walk(&w, "API-2", &TO_PR);
    let folder = w.folder("build").display().to_string();
    let started = w.start("b", "build", &["--ticket", "API-2", "--folder", &folder]);
    let id = started["id"].as_str().unwrap().to_string();
    let claude = w.session(&id).unwrap()["claude"].clone();

    // moving to pr leaves the build session running
    check(&w, "2026-11-02T09:01:00Z");
    assert_ne!(w.state_of(&id), "ended", "its PR is open: it runs on");
    assert_eq!(kept(&w, "API-2")["state"], "pr");

    // the PR merged: finishing, and the same conversation is told
    github(&w, &[(167, "API-2", "merged")]);
    check(&w, "2026-11-02T09:02:00Z");
    assert_eq!(kept(&w, "API-2")["state"], "finishing");
    assert_ne!(w.state_of(&id), "ended");
    assert_eq!(w.session(&id).unwrap()["claude"], claude);
    assert_eq!(
        w.sheet().iter().filter(|one| one["key"] == "API-2").count(),
        1
    );

    // the same picture again changes nothing
    let version = kept(&w, "API-2")["version"].clone();
    check(&w, "2026-11-02T09:03:00Z");
    assert_eq!(kept(&w, "API-2")["version"], version);
}

#[test]
fn a_jira_done_in_pr_with_every_pr_closed_moves_the_ticket_to_done() {
    let jira = jira_of(&one_task(("Done", "done")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "closed")]);
    walk(&w, "API-2", &TO_PR);
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(kept(&w, "API-2")["state"], "done");
}

#[test]
fn a_closed_unmerged_last_pr_is_over_and_a_jira_done_with_a_pr_still_open_waits() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "closed")]);
    walk(&w, "API-2", &TO_PR);
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(kept(&w, "API-2")["state"], "over");

    let jira = jira_of(&one_task(("Done", "done")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    walk(&w, "API-2", &TO_PR);
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(kept(&w, "API-2")["state"], "pr", "an open PR is not over");
}

#[test]
fn a_subtasks_end_starts_its_sibling_once_and_a_waiting_subtask_is_not_in_plan() {
    let story = issue(
        "API-1",
        "The story",
        "Story",
        ("In Progress", "indeterminate"),
        Some("active"),
    );
    let mine = [
        story,
        sub("API-2", ("Done", "done"), "API-1"),
        sub("API-3", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    github(&w, &[(167, "API-2", "merged")]);
    walk(&w, "API-2", &TO_PR);
    step(&w, "API-3", "wait");
    check(&w, "2026-11-02T09:01:00Z");
    // the sibling's turn has come: it is in plan, once
    assert_eq!(kept(&w, "API-3")["state"], "plan");
    let waits = |w: &World| {
        w.run(&[], "", &["state", "moves", "--json"]).json()["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["key"] == "API-3" && one["event"] == "sibling_done")
            .count()
    };
    assert_eq!(waits(&w), 1);
    check(&w, "2026-11-02T09:02:00Z");
    assert_eq!(waits(&w), 1, "once");
}

#[test]
fn a_subtask_that_waits_for_a_sibling_says_so_and_is_not_in_plan() {
    let mine = [
        issue(
            "API-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        sub("API-2", ("In Progress", "indeterminate"), "API-1"),
        sub("API-3", ("To Do", "new"), "API-1"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    // API-2 builds and has no PR yet: its sibling's turn comes once that PR is open (tickets/subtasks.rs)
    walk(&w, "API-2", &TO_PR[..3]);
    step(&w, "API-3", "wait");
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(kept(&w, "API-3")["state"], "waits");
    assert_eq!(
        row(&w, "API-3")["stage"]["text"],
        "Waits for a subtask · waits for API-2"
    );
}

#[test]
fn a_task_and_a_story_under_one_epic_never_wait_for_each_other() {
    let under = |key: &str, kind: &str| {
        let mut one = issue(key, "Part", kind, ("To Do", "new"), Some("active"));
        one["fields"]["parent"] = json!({"key": "API-1", "fields": {"summary": "The epic"}});
        one
    };
    let mine = [
        issue(
            "API-1",
            "The epic",
            "Epic",
            ("In Progress", "indeterminate"),
            Some("active"),
        ),
        under("API-2", "Story"),
        under("API-3", "Task"),
    ];
    let jira = jira_of(&mine);
    let w = world(&jira);
    github(&w, &[(167, "API-9", "merged")]);
    step(&w, "API-3", "wait");
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(kept(&w, "API-3")["state"], "plan", "no sibling to wait for");
}

#[test]
fn the_row_reads_the_open_pr_while_any_pr_is_open_and_the_steps_word_for_a_build() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(169, "API-2", "merged"), (172, "API-2", "open")]);
    walk(&w, "API-2", &TO_PR);
    check(&w, "2026-11-02T09:01:00Z");
    let text = row(&w, "API-2")["now"]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.starts_with("#172 open · "), "{text}");
    assert!(!text.contains("after-merge waits"), "{text}");
    assert_eq!(kept(&w, "API-2")["state"], "pr", "one PR is still open");

    // a plan session on a ticket whose step is build: the row says Building
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    walk(&w, "API-2", &["plan", "written", "build_it"]);
    let folder = w.folder("plan").display().to_string();
    w.start("p", "plan", &["--ticket", "API-2", "--folder", &folder]);
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(row(&w, "API-2")["stage"]["text"], "Building · working");

    // every PR merged or closed: only now the after-merge line
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(169, "API-2", "merged"), (172, "API-2", "closed")]);
    walk(&w, "API-2", &TO_PR);
    // its session is on it: with none the check ends the step as Over (`finish_late` in tickets/ticket.rs)
    let folder = w.folder("plan").display().to_string();
    w.start("p", "plan", &["--ticket", "API-2", "--folder", &folder]);
    check(&w, "2026-11-02T09:01:00Z");
    assert_eq!(
        row(&w, "API-2")["now"]["text"],
        "#169 merged · after-merge waits"
    );
}

#[test]
fn a_click_that_read_an_old_version_is_refused_and_a_current_one_moves_plan_ready_to_building() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    walk(&w, "API-2", &["plan", "written"]);
    check(&w, "2026-11-02T09:01:00Z");
    let shown = row(&w, "API-2");
    let version = shown["stage"]["version"].clone();
    assert_eq!(shown["stage"]["state"], "plan_ready");
    let server = Server::start(&w.s, &[]);
    let old = server.api(
        "POST",
        "/api/tickets/build",
        &json!({"key": "API-2", "version": "0"}),
    );
    assert_eq!(old.json()["ok"], false);
    assert_eq!(old.json()["message"], "This ticket changed: reload");
    assert_eq!(kept(&w, "API-2")["state"], "plan_ready");
    let right = server.api(
        "POST",
        "/api/tickets/build",
        &json!({"key": "API-2", "version": version}),
    );
    assert_eq!(right.json()["ok"], true, "{}", right.json());
    assert_eq!(kept(&w, "API-2")["state"], "build");
    server.stop();
}

#[test]
fn a_state_that_waits_for_you_reminds_once_after_its_hours() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "open")]);
    let notes = w.s.home().join("notices.log");
    let notes = notes.to_str().unwrap().to_string();
    let run = |now: &str| {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    walk(&w, "API-2", &["plan", "written"]);
    let told = || {
        std::fs::read_to_string(&notes)
            .unwrap_or_default()
            .lines()
            .count()
    };
    run("2026-11-02T12:30:00Z");
    assert_eq!(told(), 0, "waited 3 h 30 min of 4 h");
    run("2026-11-02T13:01:00Z");
    assert_eq!(told(), 1);
    assert!(std::fs::read_to_string(&notes).unwrap().contains("API-2"));
    run("2026-11-02T14:00:00Z");
    assert_eq!(told(), 1, "once");
    assert!(row(&w, "API-2")["stage"]["reminded"]
        .as_str()
        .is_some_and(|at| !at.is_empty()));
}

/// A PR of yours in Fixing with Auto-fix off and a finding open waits on you: it reminds after 4 hours, once.
#[test]
fn fixing_with_auto_fix_off_reminds_after_four_hours() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    let finding = json!({"id": "t1", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
        "comments": {"nodes": [{"author": {"login": "me"}, "body": "rename it", "url": "https://x/t1",
            "createdAt": "2026-11-02T08:00:00Z"}]}});
    let more = json!({"reviewThreads": {"nodes": [finding]}});
    github_with(&w, &[(167, "API-2", "open")], &more);
    let notes = w.s.home().join("notices.log");
    let notes = notes.to_str().unwrap().to_string();
    let run = |now: &str| {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    let told = || {
        std::fs::read_to_string(&notes)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect::<Vec<_>>()
    };
    run("2026-11-02T09:00:00Z");
    let fixing = w.run(&[], "", &["state", "list", "pr", "--json"]).json();
    assert!(fixing.to_string().contains("\"fixing\""), "{fixing}");
    run("2026-11-02T12:59:00Z");
    assert!(told().is_empty(), "{:?}", told());
    run("2026-11-02T13:01:00Z");
    assert_eq!(told().len(), 1, "{:?}", told());
    assert!(told()[0].contains("orders#167"), "{:?}", told());
    run("2026-11-02T14:00:00Z");
    assert_eq!(told().len(), 1, "once");
}

/// A teammate's PR you moved to Quiet never reminds; a Held PR of yours still does.
#[test]
fn a_teammates_pr_moved_to_quiet_never_reminds_and_your_held_pr_does() {
    let told_for = |author: Option<&str>| {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        let more = author.map_or(
            json!({}),
            |login| json!({"author": {"login": login, "name": "Dana"}}),
        );
        github_with(&w, &[(167, "API-2", "open")], &more);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap().to_string();
        let run = |now: &str| {
            *w.now.borrow_mut() = now.into();
            let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        run("2026-11-02T09:00:00Z");
        let hold = w.run(
            &[],
            "",
            &["state", "move", "pr", "orders#167", "hold", "--by", "you"],
        );
        assert_eq!(hold.code, 0, "{}", hold.err);
        run("2026-11-02T12:59:00Z");
        run("2026-11-02T13:01:00Z");
        std::fs::read_to_string(&notes)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let theirs = told_for(Some("dana"));
    assert!(theirs.is_empty(), "{theirs:?}");
    let yours = told_for(None);
    assert_eq!(yours.len(), 1, "{yours:?}");
    assert!(yours[0].contains("orders#167 waits for you"), "{yours:?}");
}

/// A PR of yours in Fixing with Auto-fix on, held by your own session of its ticket, reminds after 4 hours; without the
/// session it does not (the fix session owns the wait).
#[test]
fn fixing_held_by_your_session_reminds_after_four_hours_and_without_it_does_not() {
    let reminds = |holder: bool| {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        let finding = json!({"id": "t1", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
            "comments": {"nodes": [{"author": {"login": "me"}, "body": "rename it",
                "url": "https://x/t1", "createdAt": "2026-11-02T08:00:00Z"}]}});
        let more = json!({"reviewThreads": {"nodes": [finding]}});
        github_with(&w, &[(167, "API-2", "open")], &more);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap().to_string();
        let run = |now: &str| {
            *w.now.borrow_mut() = now.into();
            let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        run("2026-11-02T09:00:00Z");
        let on = w.s.prw(&["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        run("2026-11-02T09:01:00Z");
        if holder {
            // what the fix tick keeps while your session holds the ticket (held_session_told.rs drives that tick)
            let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
            let at = prw_core::clock::parse("2026-11-02T09:01:00Z").unwrap();
            for (kind, value) in [
                ("holdsince", at.to_string()),
                ("holdname", "API-2 void flag".into()),
            ] {
                db.execute(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    rusqlite::params![format!("note:{kind}:orders#167"), value],
                )
                .unwrap();
            }
        }
        run("2026-11-02T12:59:00Z");
        let early = std::fs::read_to_string(&notes).unwrap_or_default();
        assert!(early.is_empty(), "not at 3 hours: {early}");
        run("2026-11-02T13:01:00Z");
        let told = std::fs::read_to_string(&notes).unwrap_or_default();
        told.contains("orders#167")
    };
    assert!(reminds(true), "the hold reminds");
    assert!(!reminds(false), "the fix session alone does not");
}

#[test]
fn nothing_is_written_to_jira_by_the_flow() {
    let jira = jira_of(&one_task(("In Progress", "indeterminate")));
    let w = world(&jira);
    github(&w, &[(167, "API-2", "merged")]);
    walk(&w, "API-2", &TO_PR);
    check(&w, "2026-11-02T09:01:00Z");
    assert!(jira.writes().is_empty(), "{:?}", jira.writes());
}
