//! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the reviews group, settled by running prw. This
//! file: the review passes of other people's PRs (queue, holds, news, limits, tools). One small test per behaviour of
//! the old app; a test that fails is ignored and names the item that un-ignores it.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{check, github, CONFIG, T1, T1_5};
use common::server::Server;
use common::{tag_env, wait, World};
use serde_json::{json, Value};
use testkit::Sandbox;

/// The ids of the review sessions that run.
pub fn running(w: &World) -> Vec<String> {
    let mut ids: Vec<String> = w
        .sessions()
        .iter()
        .filter(|one| one["kind"] == "review")
        .map(|one| one["id"].as_str().unwrap().to_string())
        .collect();
    ids.sort();
    ids
}

pub fn serve(w: &World, now: &str) -> Server {
    let (args, log) = (w.log("rev-args"), w.log("rev"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

pub fn status(server: &Server) -> Value {
    server.api("GET", "/api/status", &json!({})).json()
}

/// The card of PR `number` of orders in the repo list.
pub fn card(state: &Value, number: u64) -> Value {
    state["repos"][0]["prs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["number"] == number)
        .cloned()
        .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
}

#[test]
fn a_pr_held_by_the_switch_is_taken_again_when_the_switch_goes_on() {
    let w = World::new(CONFIG);
    github(&w);
    w.s.config(&CONFIG.replace(
        "\"on\": true, \"max_lines\"",
        "\"on\": false, \"max_lines\"",
    ));
    check(&w, T1);
    assert!(running(&w).is_empty(), "Automatic review is off");
    // the switch goes on: the same PR, with no new event, is taken at the next check
    w.s.config(CONFIG);
    check(&w, T1_5);
    assert_eq!(running(&w), ["review-orders-201"], "taken again");
}

#[test]
fn a_pr_held_by_the_size_limit_is_taken_again_when_the_limit_is_raised() {
    let w = World::new(CONFIG);
    github(&w);
    w.s.config(&CONFIG.replace("\"max_lines\": 100", "\"max_lines\": 10"));
    check(&w, T1);
    assert!(running(&w).is_empty(), "12 lines are over the limit of 10");
    w.s.config(CONFIG);
    check(&w, T1_5);
    assert_eq!(running(&w), ["review-orders-201"], "taken again");
}

/// GitHub's world: PR 205 of eve, reviewed by you at its head at 09:00, as `extra` changes it.
fn reviewed_pr(w: &World, extra: Value) {
    let mut fields = json!({"additions": 8, "deletions": 0, "reviews": {"nodes": [
        {"id": "r1", "state": "COMMENTED", "body": "Looks fine, one thing to watch.", "submittedAt": "2026-11-02T09:00:00Z",
         "createdAt": "2026-11-02T09:00:00Z", "author": {"login": "me"}, "commit": {"oid": "h205"}}]}});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let prs = [(205, node(205, "eve", "Fix a thing", fields))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "205\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
}

fn turn_of_205(w: &World) -> String {
    let server = serve(w, T1_5);
    let turn = card(&status(&server), 205)["turn"]
        .as_str()
        .unwrap()
        .to_string();
    server.stop();
    turn
}

#[test]
fn a_head_reviewed_with_nothing_new_since_is_not_taken_again() {
    let w = World::new(CONFIG);
    reviewed_pr(&w, json!({}));
    check(&w, T1);
    assert!(running(&w).is_empty(), "no pass for a reviewed head");
    assert_ne!(turn_of_205(&w), "me", "nothing is waiting for you");
}

#[test]
#[ignore = "gap, item rust-parity-review-news: a reply after your review at the same head is not news in Rust, the PR stays with its author"]
fn a_teammates_reply_after_your_review_at_the_same_head_puts_the_pr_in_your_turn() {
    let w = World::new(CONFIG);
    reviewed_pr(
        &w,
        json!({"comments": {"nodes": [{"id": "c1", "url": "https://github.com/acme/orders/pull/205#c1",
            "createdAt": "2026-11-02T09:30:00Z", "body": "I changed it, please look again.", "isMinimized": false,
            "author": {"login": "eve", "__typename": "User", "name": "Eve"}}]}}),
    );
    check(&w, T1);
    let turn = turn_of_205(&w);
    assert!(
        turn == "me" || turn == "queued" || turn == "reviewing",
        "a reply came after your review: it needs you again, but the turn is {turn}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-review-news: a thread of yours that its author resolved after your review is not news in Rust"]
fn a_thread_the_author_resolved_after_your_review_is_news() {
    let w = World::new(CONFIG);
    reviewed_pr(
        &w,
        json!({"reviewThreads": {"nodes": [{"id": "PRRT_1", "isResolved": true, "isOutdated": false, "path": "b.txt", "line": 1,
            "comments": {"nodes": [{"author": {"login": "me", "name": "me"}, "body": "rename it",
                "url": "https://github.com/acme/orders/pull/205#PRRT_1", "createdAt": "2026-11-02T09:00:00Z"}]},
            "last": {"nodes": [{"author": {"login": "eve"}}]}}]}}),
    );
    check(&w, T1);
    let turn = turn_of_205(&w);
    assert!(
        turn == "me" || turn == "queued" || turn == "reviewing",
        "eve resolved your thread: that is news, but the turn is {turn}"
    );
}

fn guard(s: &Sandbox, kind: &str, call: Value) -> testkit::Run {
    let folder = s.home().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let limits =
        json!({"kind": kind, "folders": [folder.to_str().unwrap()], "jira_keys": []}).to_string();
    let mut call = call;
    call["cwd"] = json!(folder.to_str().unwrap());
    s.prw_with(
        &[("PR_WATCH_BACKGROUND", "review-orders-201")],
        &call.to_string(),
        &["guard", &limits],
    )
}

pub fn bash(s: &Sandbox, command: &str) -> testkit::Run {
    guard(
        s,
        "review",
        json!({"tool_name": "Bash", "tool_input": {"command": command}}),
    )
}

#[test]
fn a_review_may_read_and_search_but_not_browse_or_run_a_command_through_find() {
    let s = Sandbox::new(common::PRW);
    assert_eq!(bash(&s, "gh pr view 12").code, 0);
    assert_eq!(bash(&s, "grep -rn total .").code, 0);
    assert_eq!(bash(&s, "find . -name a.txt").code, 0);
    for refused in [
        "gh browse",
        "find . -delete",
        "find . -name a -exec rm {} +",
    ] {
        let run = bash(&s, refused);
        assert_eq!(run.code, 2, "{refused}: {}", run.err);
    }
}

#[test]
#[ignore = "gap, item rust-parity-review-tools: gh pr view --web (opens your browser) is allowed to a review in Rust"]
fn a_review_may_not_open_a_page_in_your_browser_with_web() {
    let s = Sandbox::new(common::PRW);
    for refused in [
        "gh pr view 12 --web",
        "gh pr view 12 -w",
        "gh run view 5 --web",
    ] {
        let run = bash(&s, refused);
        assert_eq!(run.code, 2, "{refused} opens a page: {}", run.err);
    }
}

#[test]
fn a_review_session_is_started_in_dont_ask_mode() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let args = w.launched("rev")["args"].clone();
    assert_eq!(
        common::flag(args.as_array().unwrap(), "--permission-mode"),
        "dontAsk"
    );
}

/// The permission rules a review session is started with (its `--settings`).
fn allowed(w: &World) -> Vec<String> {
    let args = w.launched("rev")["args"].clone();
    let settings = common::flag(args.as_array().unwrap(), "--settings");
    let settings: Value = serde_json::from_str(settings).unwrap();
    settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_review_is_started_with_the_skill_and_the_gh_and_git_reads() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let rules = allowed(&w);
    for rule in ["Skill(pr-review)", "Bash(gh pr view:*)", "Bash(git diff:*)"] {
        assert!(rules.contains(&rule.to_string()), "{rule}: {rules:?}");
    }
}

#[test]
#[ignore = "gap, item rust-parity-review-tools: a review has no rule to read the OpenAPI spec pages (swagger.io, spec.openapis.org)"]
fn a_review_may_read_the_public_spec_pages() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    let rules = allowed(&w);
    for site in ["swagger.io", "spec.openapis.org"] {
        let rule = format!("WebFetch(domain:{site})");
        assert!(rules.contains(&rule), "{rule}: {rules:?}");
    }
}

#[test]
#[ignore = "gap, item rust-parity-plan-limit-pass: Rust does not read Claude's limit answer in a pass; the pass goes on in its session"]
fn a_pass_that_meets_the_plan_limit_stops_and_waits_for_the_reset() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    assert_eq!(running(&w), ["review-orders-201"]);
    // the session's screen shows Claude Code's own answer
    w.s.prw(&[
        "send",
        "review-orders-201",
        "You've hit your session limit · resets 9pm (Europe/Chisinau)",
    ]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    check(&w, T1_5);
    assert!(
        wait(|| w.state_of("review-orders-201") == "ended"),
        "the pass stops, goes back in its queue and waits for the reset; it is {}",
        w.state_of("review-orders-201")
    );
    let server = serve(&w, T1_5);
    let queued = card(&status(&server), 201)["queued"].clone();
    server.stop();
    assert!(
        queued["usageWait"].is_object() || queued["held"]["reason"] == "limit",
        "{queued}"
    );
}
