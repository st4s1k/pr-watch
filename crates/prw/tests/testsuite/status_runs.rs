//! The run picker's parts (the switch, part 6): a pass keeps its steps and every row it did, `GET /api/runs` lists the
//! passes of a PR and gives one with `?at=`, a running card carries its steps (`background.progress`) and a finished
//! one shows What it did (`past.reviewed`). `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::reviewsworld::{check, github, CONFIG, T1};
use common::server::Server;
use common::shape::reads;
use common::{tag_env, World};
use serde_json::{json, Value};

const SESSION: &str = "orders-201-review";
const BOOK: &str = "to keep the lock and the status current";

fn serve(w: &World, now: &str) -> Server {
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

fn get(server: &Server, path: &str) -> Value {
    let said = server.api("GET", path, &json!({}));
    assert_eq!(said.code, 200, "{path}: {}", said.body);
    said.json()
}

/// A word of the review session at `now`, as its Claude runs it.
fn say(w: &World, now: &str, words: &[&str]) {
    *w.now.borrow_mut() = now.into();
    let run = w.run(&[("PR_WATCH_BACKGROUND", SESSION)], "", words);
    assert_eq!(run.code, 0, "{words:?}: {}", run.err);
}

/// The hook of a tool call the session made at `now`.
fn tool(w: &World, now: &str, name: &str, input: Value) {
    *w.now.borrow_mut() = now.into();
    let hook = json!({"tool_name": name, "tool_input": input}).to_string();
    let run = w.event("rev", SESSION, "tool", &hook);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn beat(w: &World, now: &str, step: &str, detail: &str) {
    say(
        w,
        now,
        &[
            "review",
            "heartbeat",
            "orders",
            "201",
            "--step",
            step,
            "--detail",
            detail,
        ],
    );
}

fn pr_201(state: &Value) -> Value {
    state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == 201)
        .cloned()
        .unwrap_or_else(|| panic!("no PR 201 in {state:#}"))
}

fn names(steps: &Value, state: &str) -> Vec<String> {
    steps
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["state"] == state)
        .map(|step| step["name"].as_str().unwrap().into())
        .collect()
}

#[test]
fn a_pass_keeps_its_steps_and_rows_and_the_page_lists_and_opens_its_runs() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let findings = w.s.home().join("findings.json");
    let review = json!({"body": "", "comments": [
        {"path": "src/a.rs", "line": 4, "body": "Rename this."},
        {"path": "src/b.rs", "line": 9, "body": "Drop this."}]});
    std::fs::write(&findings, review.to_string()).unwrap();
    let note = w.s.home().join("note.md");
    std::fs::write(&note, "Two things to fix.").unwrap();

    // the pass at work: each step with the rows its session did in it
    say(
        &w,
        "2026-11-02T10:00:10Z",
        &["review", "start-pass", "orders", "201"],
    );
    tool(
        &w,
        "2026-11-02T10:00:10Z",
        "Bash",
        json!({"command": "prw review start-pass orders 201"}),
    );
    beat(&w, "2026-11-02T10:01:00Z", "2", "reading the ticket");
    let ticket =
        json!({"file_path": "/work/API-1.xml", "description": "to know what the PR must do"});
    tool(&w, "2026-11-02T10:01:10Z", "Read", ticket);
    beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
    tool(
        &w,
        "2026-11-02T10:02:10Z",
        "Read",
        json!({"file_path": "src/a.rs"}),
    );
    tool(
        &w,
        "2026-11-02T10:02:20Z",
        "Read",
        json!({"file_path": "src/a.rs"}),
    );
    tool(
        &w,
        "2026-11-02T10:02:30Z",
        "Read",
        json!({"file_path": "src/b.rs"}),
    );
    beat(&w, "2026-11-02T10:03:00Z", "4", "looking for problems");
    tool(
        &w,
        "2026-11-02T10:03:10Z",
        "Grep",
        json!({"pattern": "unwrap", "description": "looking for a panic"}),
    );

    // a running card carries its steps: the one it is at works, the ones behind it are done
    let server = serve(&w, "2026-11-02T10:03:30Z");
    let progress = pr_201(&get(&server, "/api/status"))["background"]["progress"].clone();
    assert_eq!(
        (
            progress["step"].as_u64(),
            progress["of"].as_u64(),
            progress["name"].as_str()
        ),
        (Some(4), Some(6), Some("Find")),
        "{progress}"
    );
    assert_eq!(progress["detail"], "looking for problems");
    assert_eq!(progress["actions"], 1);
    assert_eq!(
        progress["changedAt"], "2026-11-02T10:03:10Z",
        "its newest row"
    );
    assert_eq!(
        names(&progress["steps"], "done"),
        ["Lock", "Ticket", "Code"]
    );
    assert_eq!(names(&progress["steps"], "working"), ["Find"]);
    assert_eq!(
        names(&progress["steps"], "waiting"),
        ["Comments", "Verdict"]
    );
    assert_eq!(progress["steps"][2]["actions"], 3, "{progress}");
    assert_eq!(
        progress["did"][3],
        json!(["Code", "read `src/b.rs`", "", 1, ""]),
        "{progress}"
    );
    server.stop();

    // the end: the findings go up, the verdict is posted
    beat(&w, "2026-11-02T10:04:00Z", "5", "posting comments");
    tool(
        &w,
        "2026-11-02T10:04:10Z",
        "Bash",
        json!({"command": "prw review post orders 201 findings.json"}),
    );
    say(
        &w,
        "2026-11-02T10:04:10Z",
        &[
            "review",
            "post",
            "orders",
            "201",
            findings.to_str().unwrap(),
        ],
    );
    beat(&w, "2026-11-02T10:05:00Z", "6", "posting the verdict");
    tool(
        &w,
        "2026-11-02T10:05:30Z",
        "Bash",
        json!({"command": "prw review end-pass orders 201"}),
    );
    say(
        &w,
        "2026-11-02T10:05:30Z",
        &[
            "review",
            "end-pass",
            "orders",
            "201",
            "--head",
            "h201",
            "--verdict",
            "comment",
            "--note",
            note.to_str().unwrap(),
        ],
    );

    // the list: one run, in the words the picker shows
    let server = serve(&w, "2026-11-02T10:06:00Z");
    let list = get(&server, "/api/runs?repo=orders&pr=201");
    reads(&list, "runs");
    let at = "2026-11-02T10:05:30Z";
    assert_eq!(
        list["runs"],
        json!([{"at": at, "head": "h201", "outcome": "2 findings", "tone": "amber", "findings": 2, "kind": "full"}])
    );

    // the run: six steps with their counts, and every row in the order it ran, a repeat merged
    let one = get(&server, &format!("/api/runs?repo=orders&pr=201&at={at}"));
    reads(&one, "run");
    let run = &one["run"];
    assert_eq!(run["title"], "all 6 steps done");
    assert_eq!(
        (
            run["startedAt"].as_str(),
            run["endedAt"].as_str(),
            run["head"].as_str()
        ),
        (Some("2026-11-02T10:00:10Z"), Some(at), Some("h201"))
    );
    let counts: Vec<(String, Value)> = run["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| {
            (
                step["state"].as_str().unwrap().into(),
                step["actions"].clone(),
            )
        })
        .collect();
    let done = |actions: Value| ("done".to_string(), actions);
    assert_eq!(
        counts,
        [
            done(json!(1)),
            done(json!(1)),
            done(json!(3)),
            done(json!(1)),
            done(json!(1)),
            done(json!(1))
        ],
        "{run}"
    );
    assert_eq!(
        run["steps"][1]["what"],
        "reads the story and its acceptance criteria"
    );
    assert_eq!(
        run["did"],
        json!([
            [
                "Lock",
                "pr-watch bookkeeping: review start-pass",
                BOOK,
                1,
                "bookkeeping"
            ],
            [
                "Ticket",
                "read `/work/API-1.xml`",
                "to know what the PR must do",
                1,
                ""
            ],
            ["Code", "read `src/a.rs`", "", 2, ""],
            ["Code", "read `src/b.rs`", "", 1, ""],
            [
                "Find",
                "searched for `unwrap`",
                "looking for a panic",
                1,
                ""
            ],
            [
                "Comments",
                "pr-watch bookkeeping: review post",
                BOOK,
                1,
                "bookkeeping"
            ],
            [
                "Verdict",
                "pr-watch bookkeeping: review end-pass",
                BOOK,
                1,
                "bookkeeping"
            ],
        ])
    );
    assert_eq!(
        get(&server, "/api/status")["repos"][0]["prs"][0]
            .get("past")
            .map(|past| past.is_null()),
        Some(true),
        "its session still stands open"
    );
    for (path, code) in [
        ("/api/runs?repo=orders&pr=201&at=2026-11-02T10:09:09Z", 404),
        ("/api/runs?repo=orders&pr=201&at=today", 400),
        ("/api/runs?repo=orders&pr=abc", 400),
        ("/api/runs?repo=..&pr=201", 400),
    ] {
        assert_eq!(server.api("GET", path, &json!({})).code, code, "{path}");
    }
    assert_eq!(
        get(&server, "/api/runs?repo=orders&pr=202")["runs"],
        json!([]),
        "a PR no pass ran on"
    );

    // once its session closed, the card's What it did is the run
    let closed = server.api(
        "POST",
        "/api/action",
        &json!({"action": "review-close", "repo": "orders", "pr": 201}),
    );
    assert_eq!(closed.code, 200, "{}", closed.body);
    let past = pr_201(&get(&server, "/api/status"))["past"].clone();
    let reviewed = &past["reviewed"];
    assert_eq!(reviewed["title"], "all 6 steps done", "{past}");
    assert_eq!(reviewed["steps"], run["steps"]);
    assert_eq!(reviewed["did"], run["did"]);
    assert_eq!(
        (
            reviewed["startedAt"].as_str(),
            reviewed["endedAt"].as_str(),
            reviewed["head"].as_str()
        ),
        (Some("2026-11-02T10:00:10Z"), Some(at), Some("h201"))
    );
    server.stop();
}

#[test]
fn a_stopped_pass_keeps_what_it_did_so_far_and_says_it_was_stopped() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    say(
        &w,
        "2026-11-02T10:00:10Z",
        &["review", "start-pass", "orders", "201"],
    );
    beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
    tool(
        &w,
        "2026-11-02T10:02:10Z",
        "Read",
        json!({"file_path": "src/a.rs"}),
    );
    let server = serve(&w, "2026-11-02T10:03:00Z");
    let stopped = server.api(
        "POST",
        "/api/action",
        &json!({"action": "review-stop", "repo": "orders", "pr": 201}),
    );
    assert_eq!(stopped.code, 200, "{}", stopped.body);

    let list = get(&server, "/api/runs?repo=orders&pr=201");
    reads(&list, "runs");
    assert_eq!(
        list["runs"],
        json!([{"at": "2026-11-02T10:03:00Z", "head": "h201", "outcome": "stopped", "tone": "red", "findings": 0, "kind": "full"}])
    );
    let run = get(
        &server,
        "/api/runs?repo=orders&pr=201&at=2026-11-02T10:03:00Z",
    )["run"]
        .clone();
    assert_eq!(run["title"], "stopped");
    assert_eq!(names(&run["steps"], "done"), ["Lock", "Ticket"]);
    assert_eq!(names(&run["steps"], "skipped"), ["Code"]);
    assert_eq!(run["steps"][2]["why"], "stopped during this step");
    assert_eq!(
        names(&run["steps"], "waiting"),
        ["Find", "Comments", "Verdict"]
    );
    assert_eq!(run["did"], json!([["Code", "read `src/a.rs`", "", 1, ""]]));
    server.stop();
}

#[test]
fn a_running_card_carries_the_lock_the_old_server_gave_it() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    say(
        &w,
        "2026-11-02T10:00:10Z",
        &["review", "start-pass", "orders", "201"],
    );
    beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
    tool(
        &w,
        "2026-11-02T10:02:10Z",
        "Read",
        json!({"file_path": "src/a.rs"}),
    );

    // seven minutes after its newest row: the lock is slow (300 s; stuck from 600 s), with the progress under the old names
    let server = serve(&w, "2026-11-02T10:09:10Z");
    let pr = pr_201(&get(&server, "/api/status"));
    let (lock, progress) = (&pr["lock"], &pr["background"]["progress"]);
    assert!(
        lock.is_object(),
        "a running pass fills the card's lock: {pr:#}"
    );
    for key in [
        "step", "of", "name", "detail", "waiting", "actions", "steps", "did",
    ] {
        assert_eq!(lock[key], progress[key], "lock.{key}");
    }
    assert_eq!(lock["step"], 3);
    assert_eq!(lock["detail"], "reading the code");
    assert_eq!(lock["changedAt"], "2026-11-02T10:02:10Z");
    assert_eq!(lock["age"], 420);
    assert_eq!(lock["state"], "slow");
    assert_eq!(lock["local"], true);
    server.stop();
}
