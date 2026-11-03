//! Parity check, part 2, the reviews group, part b: the private review of your own PR (what its session writes and is
//! told, when it goes out of date, who hears its report). `prw` runs as a program with real git on a temp remote, the
//! fake gh and the fake claude.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::gitworld::{remote, Remote, BRANCH, TITLE};
use common::server::Server;
use common::{tag_env, wait, World};
use serde_json::{json, Value};
use testkit::Run;

const T0: &str = "2026-11-02T10:00:00Z";
const T1: &str = "2026-11-02T10:01:00Z";
const T2: &str = "2026-11-02T10:02:00Z";
const T3: &str = "2026-11-02T10:03:00Z";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
pub const REVIEW: &str = "review-ORD-5-orders-167";

/// GitHub's world: your PR 167 at `head`, called `title`.
pub fn github(w: &World, head: &str, title: &str) {
    let fields = json!({"headRefOid": head, "headRefName": BRANCH});
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", title, fields))]).to_string()),
        ]})
        .to_string(),
    );
}

pub fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("pb-args"), w.log("pb"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
    w.run(&env, "", words)
}

pub fn session(w: &World, words: &[&str]) -> Run {
    w.run(&[("PR_WATCH_BACKGROUND", REVIEW)], "", words)
}

pub fn check(w: &World, now: &str) {
    let run = prw(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

/// `prw serve` at `now` with the files of the fake claude named `pb`.
pub fn serve(w: &World, now: &str) -> Server {
    let (args, log) = (w.log("pb-args"), w.log("pb"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
    Server::start(&w.s, &env)
}

/// The first card of your PRs, as the page reads it at `now`.
pub fn card(w: &World, now: &str) -> Value {
    let server = serve(w, now);
    let found = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
    server.stop();
    found
}

/// Review now, then the session's `self-start`: its words and the file it names.
pub fn begin(w: &World, now: &str) -> (String, String) {
    let server = serve(w, now);
    let said = server
        .api(
            "POST",
            "/api/action",
            &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
        )
        .json();
    assert_eq!(said["ok"], true, "{said}");
    server.stop();
    let start = session(w, &["review", "self-start", "orders", "167"]);
    assert_eq!(start.code, 0, "{}", start.err);
    let file = start
        .out
        .lines()
        .find_map(|line| line.strip_prefix("findings file: "))
        .unwrap()
        .to_string();
    (start.out, file)
}

/// The session writes `file` (head, a summary, `more` added) and ends the pass with it.
pub fn finish(w: &World, file: &str, head: &str, more: Value) -> Run {
    let mut text = json!({"head": head, "summary": "done", "findings": []});
    for (name, value) in more.as_object().expect("more") {
        text[name] = value.clone();
    }
    std::fs::write(file, text.to_string()).unwrap();
    session(w, &["review", "self-end", "orders", "167", "--file", file])
}

pub fn session_ends(w: &World) {
    w.s.prw(&["send", REVIEW, "quit"]);
    assert!(wait(|| w.sessions().is_empty()), "the host ended");
}

pub fn finding(title: &str, extra: Value) -> Value {
    let mut one = json!({"file": "b.txt", "line": 1, "title": title, "problem": "The name lies.",
        "fix": "let total = 1;", "severity": "critical"});
    for (name, value) in extra.as_object().expect("extra") {
        one[name] = value.clone();
    }
    one
}

pub fn world() -> (World, Remote) {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote.head, TITLE);
    check(&w, T0);
    (w, remote)
}

#[test]
#[ignore = "gap, item rust-parity-private-review: the findings file's acs rows are dropped, the card's review has no criteria table"]
fn the_private_review_keeps_the_ticket_criterion_by_criterion() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    let acs = json!([
        {"ac": "1", "says": "A cap is refused", "verdict": "met", "file": "b.txt", "line": 1},
        {"ac": "2", "says": "The empty cap too", "verdict": "partly", "file": "b.txt", "line": 2}]);
    let found = json!([finding(
        "AC 2 not met: the empty cap is accepted",
        json!({"ac": "2"})
    )]);
    let end = finish(
        &w,
        &file,
        &remote.head,
        json!({"acs": acs, "findings": found}),
    );
    assert_eq!(end.code, 0, "{}", end.err);
    let review = card(&w, T2)["review"].clone();
    assert_eq!(
        review["acs"].as_array().map(Vec::len),
        Some(2),
        "the card's review holds the criteria: {review}"
    );
    assert_eq!(
        review["findings"][0]["ac"], "2",
        "the finding names its criterion"
    );
    assert_eq!(review["findings"][0]["severity"], "critical");
}

#[test]
fn a_title_of_twelve_words_is_kept_whole_and_findings_get_the_next_ids() {
    let (w, remote) = world();
    let (start, file) = begin(&w, T1);
    assert!(start.contains("earlier findings: none"), "{start}");
    let long = "The retry never stops on a bad request and the queue grows without any end";
    let found = json!([
        finding(long, json!({})),
        finding(
            "Drop the dead line",
            json!({"line": 2, "severity": "minor"})
        ),
        finding("A third thing", json!({"line": 3})),
    ]);
    assert_eq!(
        finish(&w, &file, &remote.head, json!({"findings": found})).code,
        0
    );
    let shown = card(&w, T2)["review"]["findings"].clone();
    let ids: Vec<&str> = shown
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["orders-167-f1", "orders-167-f2", "orders-167-f3"],
        "{shown}"
    );
    assert_eq!(
        shown[0]["title"], long,
        "not cut to 8 words, as the old app"
    );
}

#[test]
#[ignore = "gap, item rust-parity-settle-verdicts: a finding whose fix only narrows the problem (closes false) is kept in Rust, the old self-end refused it"]
fn a_finding_whose_fix_only_narrows_the_problem_is_refused() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    let found = json!([finding("Narrow fix", json!({"closes": false}))]);
    let end = finish(&w, &file, &remote.head, json!({"findings": found}));
    assert_eq!(end.code, 1, "refused with why: {} {}", end.out, end.err);
    assert!(end.err.contains("narrows"), "{}", end.err);
}

#[test]
#[ignore = "gap, item rust-parity-private-review: a PR whose title was edited since the private review stays reviewed in Rust"]
fn an_edited_title_marks_the_private_review_out_of_date() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    assert_eq!(finish(&w, &file, &remote.head, json!({})).code, 0);
    session_ends(&w);
    check(&w, T2);
    assert_eq!(card(&w, T2)["current"], true, "reviewed at its head");
    github(&w, &remote.head, "ORD-5 Add the thing, with a flag");
    check(&w, T3);
    let after = card(&w, T3);
    assert_eq!(
        after["current"], false,
        "the title changed since the review: {after}"
    );
}

#[test]
#[ignore = "gap, item rust-parity-private-review: self-start of a recheck names no earlier head and prints no range"]
fn a_recheck_is_told_what_changed_since_the_last_review() {
    let (w, remote) = world();
    let (_, file) = begin(&w, T1);
    assert_eq!(finish(&w, &file, &remote.head, json!({})).code, 0);
    session_ends(&w);
    let pushed = remote.teammate_pushes(&w.s);
    github(&w, &pushed, TITLE);
    check(&w, T2);
    let (start, _) = begin(&w, T3);
    assert!(
        start.contains(&remote.head[..7]),
        "a recheck is told the head it reads since ({}): {start}",
        &remote.head[..7]
    );
}

#[test]
#[ignore = "gap, item rust-parity-session-words: a report of a private review is a record only, the story's session is told nothing"]
fn a_report_of_a_private_review_reaches_the_story_s_session() {
    let (w, _) = world();
    let (_, _) = begin(&w, T1);
    let folder = w.folder("plan");
    let plan = w.start(
        "plan-b",
        "plan",
        &[
            "--repo",
            "orders",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ],
    );
    let id = plan["id"].as_str().unwrap().to_string();
    let run = session(
        &w,
        &[
            "report",
            "the refused command broke the review",
            "--pr",
            "orders",
            "167",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let heard = || std::fs::read_to_string(w.log("plan-b")).unwrap_or_default();
    assert!(
        wait(|| heard().contains("reported")),
        "{id} hears one line: ORD-5 review of #167 reported: ...; it heard {:?}",
        heard()
    );
}
