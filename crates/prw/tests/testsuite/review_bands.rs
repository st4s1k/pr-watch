//! The bands of another's PR that nothing is new on (dev/specs/review-states.md): Approved and a clean Comments-only pass
//! are Quiet, a PR a rule leaves out is Not reviewed. `prw` run as a program with the fake gh.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::reviewsworld::{map_of, pass_answers, prw, T1, T1_5};
use common::World;
use serde_json::{json, Value};

use crate::common::reviewsworld::{card, serve, status};

const SESSION: &str = "acme-orders-171-review";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/acme-orders", "name": "acme-orders"}],
    "auto_review": {"on": true, "max_lines": 100, "max_per_day": 2, "at_once": {"prs": 1, "mine": 1}}}"#;

/// GitHub's world: PR 171 of dana at `head`, as `extra` changes it, and what a pass on it reads and posts.
fn world(w: &World, head: &str, extra: Value) {
    let mut fields = json!({"headRefOid": head, "additions": 8, "deletions": 0});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let prs = [(171, node(171, "dana", "Fix a thing", fields))];
    let mut answers = vec![
        answer(
            &[
                "api",
                "repos/acme/acme-orders/pulls?state=open&per_page=100",
            ],
            &[],
            "171\n".into(),
        ),
        answer(
            &["api", "graphql"],
            &["name=acme-orders"],
            world_for(&prs).to_string(),
        ),
    ];
    answers.extend(pass_answers("acme-orders", 171, "dana"));
    w.s.world(&json!({ "answers": answers }).to_string());
}

fn review(who: &str, state: &str, head: &str) -> Value {
    json!({"id": format!("r-{who}-{state}"), "state": state, "body": "ok", "submittedAt": "2026-11-02T09:00:00Z",
        "createdAt": "2026-11-02T09:00:00Z", "url": format!("https://github.com/acme/acme-orders/pull/171#pullrequestreview-{state}"), "author": {"login": who}, "commit": {"oid": head}})
}

fn as_session(w: &World, words: &[&str]) {
    *w.now.borrow_mut() = T1.into();
    let run = w.run(
        &[
            ("PR_WATCH_BACKGROUND", SESSION),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ],
        "",
        words,
    );
    assert_eq!(run.code, 0, "{}: {}", words.join(" "), run.err);
}

/// The pass on 171 as its session runs it: start, then end at `head` with a comment verdict.
fn run_pass(w: &World, head: &str) {
    as_session(w, &["review", "start-pass", "acme-orders", "171"]);
    as_session(
        w,
        &[
            "review",
            "end-pass",
            "acme-orders",
            "171",
            "--head",
            head,
            "--verdict",
            "comment",
        ],
    );
}

/// A check at `now`, then the card of 171 as the page reads it, and its Stages map.
fn read_with_map(w: &World, now: &str) -> (Value, Value) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = serve(w, now);
    let state = status(&server);
    (card(&state, 171), map_of(&server, "acme-orders", 171))
}

/// A check at `now`, then the card of 171 as the page reads it.
fn read(w: &World, now: &str) -> Value {
    read_with_map(w, now).0
}

/// The world with a pass started and ended at h171, so the head counts as reviewed.
fn reviewed(w: &World, extra: Value) {
    world(w, "h171", extra);
    // the check queues nothing (Auto review is off), the pass is the session's own
    let run = prw(w, T1, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run_pass(w, "h171");
}

fn approved() -> Value {
    json!({"reviews": {"nodes": [review("erin", "APPROVED", "h171")]}})
}

#[test]
fn an_approved_teammate_pr_with_nothing_new_is_quiet() {
    let w = World::new(CONFIG);
    reviewed(&w, approved());
    let one = read(&w, T1_5);
    assert_eq!(one["turn"], "done", "{one}");
    assert_eq!(one["reason"], "Approved", "{one}");
}

#[test]
fn an_approved_pr_goes_back_to_your_turn_after_a_push() {
    let w = World::new(CONFIG);
    reviewed(&w, approved());
    world(&w, "h172", approved());
    let one = read(&w, T1_5);
    // Auto review takes the new head at once, so the pass may already run: it is still your turn
    assert_eq!(one["waitingForReview"], true, "{one}");
    assert_ne!(one["turn"], "done", "{one}");
}

#[test]
fn a_clean_comments_only_pass_is_quiet() {
    let w = World::new(CONFIG);
    reviewed(&w, json!({}));
    let one = read(&w, T1_5);
    assert_eq!(one["turn"], "done", "{one}");
    assert_eq!(
        one["reason"], "Reviewed · comments only · nothing open",
        "{one}"
    );
}

#[test]
fn a_teammates_comment_after_the_clean_pass_is_your_turn() {
    let w = World::new(CONFIG);
    reviewed(&w, json!({}));
    world(
        &w,
        "h171",
        json!({"comments": {"nodes": [{"id": "c1", "url": "https://github.com/acme/acme-orders/pull/171#c1",
            "createdAt": "2026-11-02T10:03:00Z", "body": "One more thing.", "isMinimized": false,
            "author": {"login": "erin", "__typename": "User", "name": "Erin"}}]}}),
    );
    let one = read(&w, T1_5);
    assert_eq!(one["waitingForReview"], true, "{one}");
    assert_ne!(one["turn"], "done", "{one}");
}

#[test]
fn a_pr_at_level_none_is_not_reviewed() {
    let w = World::new(CONFIG);
    w.s.config(&CONFIG.replace(
        "\"repos\"",
        "\"rules\": [{\"author\": \"dana\", \"review_level\": \"none\"}], \"repos\"",
    ));
    world(&w, "h171", json!({}));
    let one = read(&w, T1_5);
    assert_eq!(one["turn"], "skipped", "{one}");
    assert!(
        one["reason"].as_str().unwrap().starts_with("Not reviewed"),
        "{one}"
    );
    assert_eq!(one["waitingForReview"], false, "{one}");
    let server = serve(&w, T1_5);
    let summary = server.api("GET", "/api/summary", &json!({})).json();
    assert_eq!(summary["yourTurn"], 0, "{summary}");
}

#[test]
fn a_draft_stays_quiet() {
    let w = World::new(CONFIG);
    world(&w, "h171", json!({"isDraft": true}));
    let one = read(&w, T1_5);
    assert_eq!(one["turn"], "done", "{one}");
    assert_eq!(one["reason"], "Draft", "{one}");
}

#[test]
fn the_maps_now_is_draft() {
    let w = World::new(CONFIG);
    world(&w, "h171", json!({"isDraft": true}));
    let (one, map) = read_with_map(&w, T1_5);
    assert_eq!(one["turn"], "done", "{one}");
    assert_eq!(map["now"]["state"], "Draft", "{map}");
}

#[test]
fn the_maps_now_is_your_turn() {
    let w = World::new(CONFIG);
    w.s.config(&CONFIG.replace("\"on\": true", "\"on\": false"));
    world(&w, "h171", json!({}));
    let (one, map) = read_with_map(&w, T1_5);
    assert_eq!(one["turn"], "me", "{one}");
    assert_eq!(map["now"]["state"], "Your turn", "{map}");
    assert_eq!(map["now"]["words"], "you", "{map}");
}

#[test]
fn the_maps_now_is_approved() {
    let w = World::new(CONFIG);
    reviewed(&w, approved());
    let (one, map) = read_with_map(&w, T1_5);
    assert_eq!(one["reason"], "Approved", "{one}");
    assert_eq!(map["now"]["state"], "Approved", "{map}");
}

#[test]
fn the_maps_now_is_not_reviewed() {
    let w = World::new(CONFIG);
    w.s.config(&CONFIG.replace(
        "\"repos\"",
        "\"rules\": [{\"author\": \"dana\", \"review_level\": \"none\"}], \"repos\"",
    ));
    world(&w, "h171", json!({}));
    let (one, map) = read_with_map(&w, T1_5);
    assert_eq!(one["turn"], "skipped", "{one}");
    assert_eq!(map["now"]["state"], "Not reviewed", "{map}");
}

#[test]
fn the_maps_now_is_merged() {
    let w = World::new(CONFIG);
    world(&w, "h171", json!({}));
    let run = prw(&w, T1, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    // 171 merges: it leaves the open list, and the next check reads it by its number
    let prs = [(
        171,
        node(
            171,
            "dana",
            "Fix a thing",
            json!({"merged": true, "closed": true}),
        ),
    )];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/acme-orders/pulls?state=open&per_page=100"], &[], "\n".into()),
            answer(&["api", "graphql"], &["name=acme-orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    let run = prw(&w, T1_5, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = serve(&w, T1_5);
    assert_eq!(
        map_of(&server, "acme-orders", 171)["now"]["state"],
        "Merged"
    );
}

#[test]
fn an_approved_pr_with_your_change_request_standing_is_not_quiet() {
    let w = World::new(CONFIG);
    let both = json!({"reviews": {"nodes": [
        review("erin", "APPROVED", "h171"), review("me", "CHANGES_REQUESTED", "h171")]}});
    reviewed(&w, json!({}));
    world(&w, "h171", both);
    let one = read(&w, T1_5);
    assert_eq!(one["turn"], "author", "{one}");
}

#[test]
fn a_pr_with_an_ended_run_and_open_findings_says_authors_turn_not_ended() {
    let w = World::new(CONFIG);
    let both = json!({"reviews": {"nodes": [
        review("erin", "APPROVED", "h171"), review("me", "CHANGES_REQUESTED", "h171")]}});
    reviewed(&w, json!({}));
    world(&w, "h171", both);
    let (one, map) = read_with_map(&w, T1_5);
    assert_eq!(one["turn"], "author", "{one}");
    assert_eq!(map["now"]["state"], "Author's turn", "{map}");
    assert_eq!(map["now"]["words"], "the author", "{map}");
    let done: Vec<&str> = map["done"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["state"].as_str().unwrap())
        .collect();
    assert_eq!(done, ["Queued", "Reviewing now"], "{map}");
}
