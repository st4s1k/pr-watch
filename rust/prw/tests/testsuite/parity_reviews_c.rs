//! Parity check, part 2, the reviews group, part c: the threads of your PR (who is told, who answers, the rounds of a
//! debate), sessions and the network. `prw` runs as a program with the fake gh and the fake claude.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::kept;
use common::{wait, World};
use serde_json::{json, Value};
use testkit::Sandbox;

const FIXING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
pub const A: &str = "2026-11-02T10:00:00Z";
pub const B: &str = "2026-11-02T10:01:00Z";
const LATE: &str = "2026-11-02T10:13:00Z";
const STUCK: &str = "2026-11-02T10:30:00Z";
const FIX: &str = "fix-ORD-5-orders-167";

pub fn thread(id: &str, by: &str, body: &str) -> Value {
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
}

/// GitHub's world: PR 167 of yours with a finding of yours and a comment of a teammate.
fn mine_github(w: &World) {
    mine_github_with(
        w,
        vec![
            thread("PRRT_me", "me", "rename it"),
            thread("t-1", "ann", "why?"),
        ],
    );
}

/// GitHub's world: PR 167 of yours with the threads given.
pub fn mine_github_with(w: &World, threads: Vec<Value>) {
    let fields = json!({"reviewThreads": {"nodes": threads}});
    let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

pub fn at(w: &World, now: &str, words: &[&str]) -> testkit::Run {
    *w.now.borrow_mut() = now.into();
    w.run(&[], "", words)
}

pub fn my_card(w: &World, now: &str) -> Value {
    let server = common::server::Server::start(&w.s, &[("PRW_NOW", now)]);
    let found = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
    server.stop();
    found
}

/// A world with the PR checked once, a finding f1 and a fix session told about it.
pub fn told() -> World {
    told_on(mine_github)
}

/// `told()` on the GitHub world that `github` sets up.
pub fn told_on(github: impl Fn(&World)) -> World {
    let w = World::new(FIXING);
    github(&w);
    assert_eq!(at(&w, A, &["check", "--once"]).code, 0);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    let found = [
        "state",
        "item",
        "orders#167",
        "f1",
        "found",
        "--by",
        "app",
        "--job",
        &job,
        "--kind",
        "finding",
    ];
    assert_eq!(at(&w, A, &found).code, 0);
    let folder = w.folder("fix");
    w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "167",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let run = at(&w, B, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    w
}

fn told_lines(w: &World) -> usize {
    std::fs::read_to_string(w.log("fix")).map_or(0, |text| text.lines().count())
}

fn item_state(w: &World, id: &str) -> String {
    let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["item"] == id)
        .map_or(String::new(), |i| i["state"].as_str().unwrap().into())
}

#[test]
fn the_review_has_no_word_to_answer_a_handed_change_and_the_fix_session_has() {
    let s = Sandbox::new(common::PRW);
    let folder = s.home().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let call = |kind: &str, command: &str| {
        let limits = json!({"kind": kind, "folders": [folder.to_str().unwrap()], "jira_keys": []})
            .to_string();
        let hook = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder.to_str().unwrap()});
        s.prw_with(&[], &hook.to_string(), &["guard", &limits]).code
    };
    for command in [
        "prw change-done orders 167 h1 done",
        "prw ack orders 167 h1",
        "prw comment orders 167 h1 fixed why",
    ] {
        assert_eq!(call("review", command), 2, "{command}");
        assert_eq!(call("fix", command), 0, "{command}");
    }
}

#[test]
fn a_session_that_has_not_answered_in_ten_minutes_is_reminded_once() {
    let w = told();
    let before = told_lines(&w);
    assert!(before >= 1, "the work was told");
    assert_eq!(at(&w, LATE, &["check", "--once"]).code, 0);
    assert!(
        told_lines(&w) > before,
        "no reminder after 12 minutes: {} lines",
        told_lines(&w)
    );
    let reminded = told_lines(&w);
    assert_eq!(at(&w, STUCK, &["check", "--once"]).code, 0);
    assert_eq!(told_lines(&w), reminded, "a second reminder was sent");
    let owner = my_card(&w, STUCK)["thread"]["owners"]["t-1"].clone();
    assert_eq!(
        (owner["kind"].as_str(), owner["nudged"].as_str()),
        (Some("stuck"), Some(LATE)),
        "{owner}"
    );
}

#[test]
fn a_session_held_by_a_prompt_waits_for_you_and_is_not_called_stuck() {
    let w = told();
    let run = w.event("fix", FIX, "approval", "{}");
    assert_eq!(run.code, 0, "{}", run.err);
    let owner = my_card(&w, STUCK)["thread"]["owners"]["t-1"].clone();
    assert_eq!(owner["kind"], "approval", "{owner}");
}

#[test]
fn two_checks_at_the_same_moment_tell_the_session_once() {
    let w = World::new(FIXING);
    mine_github(&w);
    let folder = w.folder("fix");
    w.start(
        "fix",
        "fix",
        &[
            "--repo",
            "orders",
            "--pr",
            "167",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| w.s.prw_with(&[("PRW_NOW", A)], "", &["check", "--once"]));
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(500));
    let text = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
    assert_eq!(
        text.lines().filter(|line| line.contains("t-1")).count(),
        1,
        "{text}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-session-words: a message to a story's session carries no list of the story's PRs"]
fn a_message_to_a_session_carries_the_state_of_its_storys_prs() {
    let w = told();
    let text = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
    assert!(text.contains("PRs now"), "no footer: {text}");
}

#[test]
#[ignore = "gap, item rust-parity-settle-verdicts: the review session has no word to give its verdict on your session's answer"]
fn the_review_gives_its_verdict_on_your_sessions_answer() {
    let w = told();
    assert_eq!(
        at(&w, B, &["reply", "orders", "167", "f1", "Is it needed?"]).code,
        0
    );
    assert_eq!(item_state(&w, "f1"), "debating");
    let words = [
        "review",
        "settle",
        "orders",
        "167",
        "f1",
        "agreed",
        "rename it",
    ];
    let run = w.run(
        &[("PR_WATCH_BACKGROUND", "review-ORD-5-orders-167")],
        "",
        &words,
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(item_state(&w, "f1"), "agreed");
}

#[test]
#[ignore = "gap, item rust-parity-settle-verdicts: rounds without agreement stay Debating for ever; the old app sent the finding to you at the third"]
fn three_rounds_with_no_agreement_go_to_you() {
    let w = told();
    for round in 1..=4 {
        assert_eq!(
            at(
                &w,
                B,
                &["reply", "orders", "167", "f1", &format!("round {round}")]
            )
            .code,
            0
        );
    }
    assert_eq!(item_state(&w, "f1"), "your_call", "after four rounds");
}

#[test]
fn each_fix_session_hears_only_its_own_pr() {
    let w = World::new(FIXING);
    let a = node(
        167,
        "me",
        "ORD-5 Add the thing",
        json!({"reviewThreads": {"nodes": [thread("t-a", "ann", "why167?")]}}),
    );
    let b = node(
        168,
        "me",
        "ORD-6 Add the other",
        json!({"reviewThreads": {"nodes": [thread("t-b", "ann", "why168?")]}}),
    );
    w.s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n168\n".into()),
        answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, a), (168, b)]).to_string())]}).to_string());
    for (tag, pr, ticket) in [("fa", "167", "ORD-5"), ("fb", "168", "ORD-6")] {
        let folder = w.folder(tag);
        w.start(
            tag,
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                pr,
                "--ticket",
                ticket,
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
    }
    assert_eq!(at(&w, A, &["check", "--once"]).code, 0);
    let heard = |tag: &str| std::fs::read_to_string(w.log(tag)).unwrap_or_default();
    assert!(
        wait(|| heard("fa").contains("why167") && heard("fb").contains("why168")),
        "{} | {}",
        heard("fa"),
        heard("fb")
    );
    assert!(!heard("fa").contains("why168") && !heard("fb").contains("why167"));
}
