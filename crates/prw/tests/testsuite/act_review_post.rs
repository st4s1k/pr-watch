//! The act of a review or comment post, on its own: `prw` run as a program with the fake gh logging every call. Where a
//! PR's rule says Comments only (also when no rule answers) a full pass posts its comments and the closing note, and
//! GitHub sees no approval and, once the lock is dismissed, no change request; end-pass refuses an approval or a
//! change request there and posts nothing. With Full review and Approve by itself off, no approval is posted until you
//! press Approve, and then once, at the head the pass offered. With it on for everyone, as Settings saves it
//! (`{"on": true}`), a clear pass approves once at the head; a rule's or a repo's own plain true or false wins over
//! it. Each comment is posted once with its one footer.
use crate::common;
use prw_core::statedir::StateDir;

use common::ghworld::{answer, no_threads};
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
const COMMENTS_ONLY: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const FULL_MANUAL: &str = r#"{"me": "me", "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
// Settings saves Approve by itself for everyone as an object, {"on": true}.
// A rule's and a repo's own switch is a plain true or false.
const FULL_AUTO: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const FULL_SAVED_OFF: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": false},
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const RULE_OFF_OVER_ON: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
    "rules": [{"repo": "orders", "auto_approve": false}],
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const RULE_ON_OVER_OFF: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": false},
    "rules": [{"repo": "orders", "auto_approve": true}],
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REPO_OFF_OVER_ON: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders", "auto_approve": false}]}"#;

fn world(s: &Sandbox) {
    world_with(s, no_threads());
}

/// The PR's review threads as GitHub answers them, `bodies` each opened by `me`.
fn threads_of_me(bodies: &[&str]) -> Value {
    let nodes: Vec<Value> = bodies
        .iter()
        .enumerate()
        .map(|(n, body)| {
            json!({"id": format!("t{n}"), "isResolved": false, "isOutdated": false, "path": "src/a.rs",
                "line": 4, "comments": {"nodes": [{"author": {"login": "me"}, "body": body}]}})
        })
        .collect();
    answer(
        &["api", "graphql"],
        &["reviewThreads(first: 100)"],
        json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": nodes}}}}})
            .to_string(),
    )
}

fn world_with(s: &Sandbox, threads: Value) {
    s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", REVIEWS], &["event=APPROVE"], "9003\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
            threads,
        ]})
        .to_string(),
    );
}

fn prw(s: &Sandbox, words: &[&str]) -> Run {
    s.prw_with(&[("PR_WATCH_BACKGROUND", "s1")], "", words)
}

fn posts(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("event=") || call.contains("issues/301/comments"))
        .collect()
}

fn count(list: &[String], text: &str) -> usize {
    list.iter().filter(|call| call.contains(text)).count()
}

fn refused(run: &Run) {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
}

fn started(s: &Sandbox) {
    let run = prw(s, &["review", "start-pass", "orders", "301"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn end(s: &Sandbox, verdict: &str) -> Run {
    let note = s.home().join("note.md");
    std::fs::write(&note, "Nothing outstanding.").unwrap();
    prw(
        s,
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            verdict,
            "--note",
            note.to_str().unwrap(),
        ],
    )
}

fn findings(s: &Sandbox) -> Run {
    let file = s.home().join("findings.json");
    let review = json!({"body": "", "comments": [
        {"path": "src/a.rs", "line": 4, "body": "Rename this."},
        {"path": "src/b.rs", "line": 9, "body": "Drop this."},
    ]});
    std::fs::write(&file, review.to_string()).unwrap();
    prw(
        s,
        &["review", "post", "orders", "301", file.to_str().unwrap()],
    )
}

#[test]
fn comments_only_posts_comments_and_a_note_and_never_an_approval_or_a_change_request_after_the_lock(
) {
    // the default: no rule answers, so Comments only
    let s = Sandbox::new(PRW);
    s.config(COMMENTS_ONLY);
    world(&s);
    started(&s);
    assert_eq!(findings(&s).code, 0);

    // an approval or a change request is refused, one line, and nothing more is posted
    let before = posts(&s);
    refused(&end(&s, "approve"));
    refused(&end(&s, "request"));
    assert_eq!(posts(&s), before, "a refused end posts nothing");

    let done = end(&s, "comment");
    assert_eq!(done.code, 0, "{}", done.err);
    let all = posts(&s);
    assert_eq!(count(&all, "event=APPROVE"), 0, "{all:?}");
    assert_eq!(
        count(&all, "event=REQUEST_CHANGES"),
        1,
        "only the lock: {all:?}"
    );
    assert_eq!(
        count(&all, "event=DISMISS"),
        1,
        "the lock is dismissed: {all:?}"
    );
    let lock_at = all
        .iter()
        .position(|call| call.contains("event=REQUEST_CHANGES"))
        .unwrap();
    let dismiss_at = all
        .iter()
        .position(|call| call.contains("event=DISMISS"))
        .unwrap();
    assert!(lock_at < dismiss_at, "{all:?}");
    // the findings and the comment review that carries the triage: each once, each with its one footer
    assert_eq!(count(&all, "event=COMMENT"), 2, "{all:?}");
    assert_eq!(
        count(&all, "issues/301/comments"),
        0,
        "no separate note: {all:?}"
    );
    let findings_review = all
        .iter()
        .find(|call| call.contains("Rename this."))
        .unwrap();
    assert_eq!(
        findings_review.matches("🤖 Written by AI.").count(),
        2,
        "one footer on each comment"
    );
    let note = all
        .iter()
        .find(|call| call.contains("**Triage: head"))
        .unwrap();
    assert_eq!(note.matches("🤖 Written by AI.").count(), 1, "{note}");
}

#[test]
fn an_inline_comment_goes_up_without_a_side_field_so_an_enterprise_schema_accepts_it() {
    let s = Sandbox::new(PRW);
    s.config(COMMENTS_ONLY);
    world(&s);
    started(&s);
    assert_eq!(findings(&s).code, 0);
    let review = posts(&s)
        .into_iter()
        .find(|call| call.contains("Rename this."))
        .unwrap();
    assert!(review.contains("comments[0][line]=4"), "{review}");
    assert!(!review.contains("side"), "{review}");
}

#[test]
fn a_full_review_that_ends_with_request_posts_no_review_and_dismisses_its_lock() {
    let s = Sandbox::new(PRW);
    s.config(FULL_MANUAL);
    world(&s);
    started(&s);
    let done = end(&s, "request");
    assert_eq!(done.code, 0, "{}", done.err);
    let all = posts(&s);
    assert_eq!(
        count(&all, "event=REQUEST_CHANGES"),
        1,
        "only the lock: {all:?}"
    );
    assert_eq!(count(&all, "event=DISMISS"), 1, "{all:?}");
    assert_eq!(count(&all, "event=APPROVE"), 0, "{all:?}");
    assert_eq!(count(&all, "event=COMMENT"), 0, "{all:?}");
    assert_eq!(count(&all, "issues/301/comments"), 1, "the note: {all:?}");
}

#[test]
fn full_review_with_approve_by_itself_off_posts_no_approval_until_you_press_approve_and_then_once()
{
    let s = Sandbox::new(PRW);
    s.config(FULL_MANUAL);
    world(&s);
    started(&s);
    refused(&end(&s, "approve"));
    let done = end(&s, "comment");
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!(count(&posts(&s), "event=APPROVE"), 0, "{:?}", posts(&s));

    let server = Server::start(&s, &[]);
    let press = |head: &str| -> Value {
        let reply = server.api(
            "POST",
            "/api/approve",
            &json!({"repo": "orders", "pr": 301, "head": head}),
        );
        reply.json()
    };
    assert_eq!(press("h999")["ok"], false, "not the head the pass offered");
    assert_eq!(count(&posts(&s), "event=APPROVE"), 0);
    assert_eq!(press("h301")["ok"], true);
    assert_eq!(press("h301")["ok"], false, "once");
    server.stop();
    let all = posts(&s);
    assert_eq!(count(&all, "event=APPROVE"), 1, "{all:?}");
    assert!(
        all.iter()
            .any(|call| call.contains("event=APPROVE") && call.contains("commit_id=h301")),
        "{all:?}"
    );
}

#[test]
fn full_review_with_approve_by_itself_on_approves_once_at_the_head() {
    let s = Sandbox::new(PRW);
    s.config(FULL_AUTO);
    world(&s);
    started(&s);
    let done = end(&s, "approve");
    assert_eq!(done.code, 0, "{}", done.err);
    let all = posts(&s);
    assert_eq!(count(&all, "event=APPROVE"), 1, "{all:?}");
    assert!(
        all.iter()
            .any(|call| call.contains("event=APPROVE") && call.contains("commit_id=h301")),
        "{all:?}"
    );
}

/// A clear full review ends with `approve` under `config`: that run, and how many approvals GitHub got.
fn approve_under(config: &str) -> (Run, usize) {
    let s = Sandbox::new(PRW);
    s.config(config);
    world(&s);
    started(&s);
    let run = end(&s, "approve");
    (run, count(&posts(&s), "event=APPROVE"))
}

#[test]
fn approve_by_itself_saved_off_for_everyone_approves_nothing() {
    let (run, approvals) = approve_under(FULL_SAVED_OFF);
    refused(&run);
    assert_eq!(approvals, 0);
}

#[test]
fn a_rules_or_a_repos_own_switch_wins_over_the_saved_everyone_switch() {
    for (config, code, approvals) in [
        (RULE_OFF_OVER_ON, 1, 0),
        (REPO_OFF_OVER_ON, 1, 0),
        (RULE_ON_OVER_OFF, 0, 1),
    ] {
        let (run, posted) = approve_under(config);
        assert_eq!(
            (run.code, posted),
            (code, approvals),
            "{config}: {} {}",
            run.out,
            run.err
        );
    }
}

#[test]
fn the_switch_of_these_tests_is_the_shape_settings_saves() {
    let s = Sandbox::new(PRW);
    s.config(FULL_MANUAL);
    prw_settings::set::key(
        &StateDir::new(s.state()),
        &["auto_approve", "on"],
        json!(true),
        "the test",
    )
    .unwrap();
    let saved = std::fs::read_to_string(s.state().join("config.json")).unwrap();
    let saved: Value = serde_json::from_str(&saved).unwrap();
    let used: Value = serde_json::from_str(FULL_AUTO).unwrap();
    assert_eq!(saved["auto_approve"], used["auto_approve"]);
}

#[test]
fn two_inline_comments_with_helm_braces_go_up_each_whole() {
    let s = Sandbox::new(PRW);
    s.config(COMMENTS_ONLY);
    world(&s);
    started(&s);
    let file = s.home().join("findings.json");
    let review = json!({"body": "", "comments": [
        {"path": "chart/a.yaml", "line": 4, "body": "Quote {{ .Values.name }} here."},
        {"path": "chart/b.yaml", "line": 9, "body": "Drop this."},
    ]});
    std::fs::write(&file, review.to_string()).unwrap();
    let done = prw(
        &s,
        &["review", "post", "orders", "301", file.to_str().unwrap()],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    let post = posts(&s)
        .into_iter()
        .find(|call| call.contains("Quote"))
        .unwrap();
    for want in [
        "comments[0][path]=chart/a.yaml",
        "comments[0][line]=4",
        "comments[0][body]=Quote {{ .Values.name }} here.",
        "comments[1][path]=chart/b.yaml",
        "comments[1][line]=9",
        "comments[1][body]=Drop this.",
    ] {
        assert!(post.contains(want), "{want} missing in {post}");
    }
}

fn request_under(bodies: &[&str]) -> (Run, Vec<String>) {
    let s = Sandbox::new(PRW);
    s.config(FULL_MANUAL);
    world_with(&s, threads_of_me(bodies));
    started(&s);
    let done = end(&s, "request");
    let all = posts(&s);
    (done, all)
}

#[test]
fn request_is_refused_when_every_open_finding_is_already_there() {
    let (done, all) = request_under(&["Already there: Rename this."]);
    assert_eq!(done.code, 1, "{}", done.out);
    assert!(done.err.contains("Already there"), "{}", done.err);
    assert_eq!(count(&all, "event=DISMISS"), 0, "{all:?}");
}

#[test]
fn request_stands_for_a_finding_on_a_changed_line() {
    let (done, _) = request_under(&["Rename this."]);
    assert_eq!(done.code, 0, "{}", done.err);
}

#[test]
fn request_stands_with_one_finding_of_each_kind() {
    let (done, _) = request_under(&["Already there: Old.", "Rename this."]);
    assert_eq!(done.code, 0, "{}", done.err);
}

#[test]
fn post_writes_already_there_in_front_of_an_existing_comment() {
    let s = Sandbox::new(PRW);
    s.config(COMMENTS_ONLY);
    world(&s);
    started(&s);
    let file = s.home().join("findings.json");
    let review = json!({"body": "", "comments": [
        {"path": "src/a.rs", "line": 4, "body": "Old bug.", "existing": true},
        {"path": "src/b.rs", "line": 9, "body": "New bug."},
    ]});
    std::fs::write(&file, review.to_string()).unwrap();
    let done = prw(
        &s,
        &["review", "post", "orders", "301", file.to_str().unwrap()],
    );
    assert_eq!(done.code, 0, "{}", done.err);
    let post = posts(&s)
        .into_iter()
        .find(|call| call.contains("Old bug"))
        .unwrap();
    assert!(
        post.contains("comments[0][body]=Already there: Old bug."),
        "{post}"
    );
    assert!(post.contains("comments[1][body]=New bug."), "{post}");
}
