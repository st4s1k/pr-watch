//! The act of a review or comment post, on its own: `prw` run as a program with the fake gh logging every call. Where a
//! PR's rule says Comments only (also when no rule answers) a full pass posts its comments and the closing note, and
//! GitHub sees no approval and, once the lock is dismissed, no change request; end-pass refuses an approval or a
//! change request there and posts nothing. With Full review and Approve by itself off, no approval is posted until you
//! press Approve, and then once, at the head the pass offered. Each comment is posted once with its one footer.
mod common;

use common::ghworld::answer;
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
const COMMENTS_ONLY: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const FULL_MANUAL: &str = r#"{"me": "me", "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const FULL_AUTO: &str = r#"{"me": "me", "review_level": "full", "auto_approve": true,
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn world(s: &Sandbox) {
    s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", REVIEWS], &["event=APPROVE"], "9003\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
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
    // the findings, the closing comment and the note: each once, each with its one footer
    assert_eq!(count(&all, "event=COMMENT"), 2, "{all:?}");
    assert_eq!(count(&all, "issues/301/comments"), 1, "{all:?}");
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
        .find(|call| call.contains("issues/301/comments"))
        .unwrap();
    assert_eq!(note.matches("🤖 Written by AI.").count(), 1, "{note}");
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
