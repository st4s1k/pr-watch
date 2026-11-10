//! Reviews in prw, part 2 end to end: the review session's words. `prw` runs as a program with the fake gh. A pass
//! claims a PR and locks it, refreshes the lock, posts its findings and ends: the verdict and the triage note go up,
//! the lock is dismissed with its final body, the head is marked and the claim is released. A failed post is exit 1 and
//! one line, marks nothing and still frees the claim; a lock left on is taken off at the next tidy; end-pass answers
//! before its posting is done.
use crate::common;

use common::ghworld::answer;
use common::PRW;
use serde_json::{json, Value};
use testkit::{Run, Sandbox};

const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";
const LONG: &str =
    "<sub>🤖 Written by AI. If this comment is wrong or you disagree with it, resolve the thread.</sub>";
const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

fn world(s: &Sandbox, more: Vec<Value>) {
    let mut answers = more;
    answers.extend([
        answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
        answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
        answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
        answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
        answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
        answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
        answer(&["api", "repos/acme/orders/issues/comments/7001"], &[], String::new()),
        answer(&["api", &format!("{REVIEWS}/9002")], &[], "NODE9002\n".into()),
        answer(&["api", "graphql"], &["resolveReviewThread"], "{}".into()),
        answer(&["api", "graphql"], &["minimizeComment"], "{}".into()),
        answer(
            &["api", "graphql"],
            &["reviewThreads"],
            json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
                {"id": "t-1", "isResolved": false, "isOutdated": false, "path": "src/a.rs", "line": 4,
                 "comments": {"nodes": [{"author": {"login": "me"}, "body": "Rename it."},
                    {"author": {"login": "vic"}, "body": "Done, see 15978.\nSecond line."}]}},
                {"id": "t-2", "isResolved": true, "resolvedBy": {"login": "ann"}, "isOutdated": false,
                 "path": "src/b.rs", "line": 9,
                 "comments": {"nodes": [{"author": {"login": "me"}, "body": "Drop it."}]}},
            ]}}}}})
            .to_string(),
        ),
    ]);
    s.world(&json!({ "answers": answers }).to_string());
}

fn prw(s: &Sandbox, session: &str, words: &[&str]) -> Run {
    s.prw_with(&[("PR_WATCH_BACKGROUND", session)], "", words)
}

fn calls(s: &Sandbox) -> Vec<String> {
    s.gh_calls().iter().map(|call| call.join(" ")).collect()
}

/// The calls that wrote to GitHub: a POST or an edit, a dismissal, a delete or a GraphQL mutation.
fn writes(s: &Sandbox) -> Vec<String> {
    calls(s)
        .into_iter()
        .filter(|call| {
            call.contains("event=")
                || call.contains("body=")
                || call.contains("DELETE")
                || call.contains("mutation")
        })
        .collect()
}

fn with<'a>(list: &'a [String], text: &str) -> Vec<&'a String> {
    list.iter().filter(|call| call.contains(text)).collect()
}

/// The body one call carried: the text after `body=` up to the call's next flag.
fn body_of(call: &str) -> String {
    let at = call.find("body=").expect("a body");
    let rest = &call[at + 5..];
    rest.split(" -f ").next().unwrap().to_string()
}

fn one_line(run: &Run) -> String {
    assert_eq!(run.code, 0, "{}", run.err);
    run.out.trim().to_string()
}

fn refused(run: &Run) -> String {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
    run.err.trim().to_string()
}

fn footers(body: &str) -> usize {
    body.matches("🤖 Written by AI.").count()
}

fn note(s: &Sandbox, text: &str) -> String {
    let file = s.home().join("note.md");
    std::fs::write(&file, text).unwrap();
    file.to_str().unwrap().to_string()
}

fn findings(s: &Sandbox) -> String {
    let file = s.home().join("findings.json");
    let review = json!({"body": "", "comments": [
        {"path": "src/a.rs", "line": 4, "body": "Rename this.\n\n```rust\nlet total = 1;\n```"},
        {"path": "src/b.rs", "line": 9, "body": "Drop this."},
    ]});
    std::fs::write(&file, review.to_string()).unwrap();
    file.to_str().unwrap().to_string()
}

#[test]
fn a_pass_claims_locks_posts_and_ends_with_one_lock_one_verdict_and_one_note() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, vec![]);

    // the claim and the lock: one change request, "Reviewing · step 1 of 6", the fold of how it works, one footer
    let start = prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
    let said = start.out.clone();
    assert_eq!(start.code, 0, "{}", start.err);
    assert!(
        said.contains("head: h301") && said.contains("lock: 9001"),
        "{said}"
    );
    assert!(said.contains("review level: comments"), "{said}");
    assert!(
        said.contains("mergeable: unknown\nbase PR: unknown\n"),
        "{said}"
    );
    let lock = calls(&s);
    let locks = with(&lock, "event=REQUEST_CHANGES");
    assert_eq!(locks.len(), 1, "{lock:?}");
    let body = body_of(locks[0]);
    assert!(body.contains("**Reviewing** · step 1 of 6"), "{body}");
    assert!(
        !body.contains("What the review"),
        "no question yet, no fold: {body}"
    );
    assert!(
        body.trim_end().ends_with(SHORT) && footers(&body) == 1,
        "{body}"
    );

    // a second session cannot take the same PR
    let second = prw(&s, "s2", &["review", "start-pass", "orders", "301"]);
    assert!(refused(&second).contains("s1"), "{}", second.err);
    assert_eq!(
        with(&calls(&s), "event=REQUEST_CHANGES").len(),
        1,
        "no second lock"
    );

    // the heartbeat edits the lock's body: the step, still one footer
    one_line(&prw(
        &s,
        "s1",
        &[
            "review",
            "heartbeat",
            "orders",
            "301",
            "--step",
            "3",
            "--detail",
            "reading the code",
        ],
    ));
    let beat = calls(&s);
    let edits = with(&beat, "reviews/9001 -X PUT");
    // the start edited the lock once at once (step 1), the heartbeat is the second edit
    assert_eq!(edits.len(), 2, "{beat:?}");
    let body = body_of(edits[1]);
    assert!(
        body.contains("step 3 of 6") && body.contains("reading the code"),
        "{body}"
    );
    assert_eq!(footers(&body), 1, "{body}");

    // the threads, a resolve and a hide
    let threads = prw(&s, "s1", &["review", "threads", "orders", "301"]);
    assert_eq!(threads.code, 0, "{}", threads.err);
    assert!(
        threads.out.contains("t-1") && threads.out.contains("open"),
        "{}",
        threads.out
    );
    assert!(threads.out.contains("resolved by ann"), "{}", threads.out);
    assert!(
        threads.out.contains("\n  vic: Done, see 15978.\n"),
        "a reply is missing: {}",
        threads.out
    );
    one_line(&prw(&s, "s1", &["review", "resolve", "orders", "t-1"]));
    one_line(&prw(&s, "s1", &["review", "hide", "orders", "301", "9002"]));

    // the findings go up as one comments review, each comment with the long footer
    one_line(&prw(
        &s,
        "s1",
        &["review", "post", "orders", "301", &findings(&s)],
    ));
    let posted = calls(&s);
    let review = with(&posted, "event=COMMENT");
    assert_eq!(review.len(), 1, "{posted:?}");
    assert_eq!(review[0].matches(LONG).count(), 2, "{}", review[0]);
    assert_eq!(footers(review[0]), 2, "{}", review[0]);

    // the end: final body, dismissal, then the note, in this order; marked and released
    let before = writes(&s).len();
    let file = note(&s, "Nothing outstanding.");
    let end = prw(
        &s,
        "s1",
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            &file,
        ],
    );
    one_line(&end);
    let all = writes(&s);
    let after: Vec<&String> = all.iter().skip(before).collect();
    assert!(
        after[0].contains("reviews/9001 -X PUT") && body_of(after[0]).contains("Reviewed"),
        "{after:?}"
    );
    assert!(
        after[1].contains("reviews/9001/dismissals") && after[1].contains("event=DISMISS"),
        "{after:?}"
    );
    // one post: a COMMENT review whose body is the framed triage text, and no separate note
    let reviews: Vec<&&String> = after
        .iter()
        .filter(|call| call.contains("event=COMMENT"))
        .collect();
    assert_eq!(reviews.len(), 1, "{after:?}");
    let note_body = body_of(reviews[0]);
    assert!(
        note_body.starts_with("**Triage: head `h301`.**")
            && note_body.contains("Nothing outstanding.")
            && note_body.trim_end().ends_with(SHORT)
            && !note_body.contains("Reviewed:"),
        "{note_body}"
    );
    assert_eq!(footers(&note_body), 1, "{note_body}");
    assert!(
        after
            .iter()
            .all(|call| !call.contains("issues/301/comments")),
        "{after:?}"
    );
    let everything = calls(&s);
    assert!(
        with(&everything, "event=APPROVE").is_empty()
            && with(&everything, "event=REQUEST_CHANGES").len() == 1,
        "{everything:?}"
    );

    // the head is marked: no new pass for it; the claim is free: a pass on a new head can take it
    let again = prw(&s, "s3", &["review", "start-pass", "orders", "301"]);
    assert!(refused(&again).contains("reviewed"), "{}", again.err);
    one_line(&prw(
        &s,
        "s3",
        &["review", "claim", "orders", "301", "--head", "h302"],
    ));
    one_line(&prw(&s, "s3", &["review", "release", "orders", "301"]));

    // the next pass's triage replaces the last one: the review that carried it is hidden after the new one is up
    let second_note = note(&s, "One thing is open.");
    world(
        &s,
        vec![answer(
            &["api", REVIEWS],
            &["event=COMMENT"],
            "9003\n".into(),
        )],
    );
    prw(
        &s,
        "s4",
        &[
            "review", "claim", "orders", "301", "--head", "h301", "--full",
        ],
    );
    let before = calls(&s).len();
    one_line(&end_comment(&s, "s4", &second_note));
    let last: Vec<String> = calls(&s).into_iter().skip(before).collect();
    let up = last
        .iter()
        .position(|call| call.contains("event=COMMENT"))
        .expect("a review");
    let hidden = last
        .iter()
        .position(|call| call.contains("minimizeComment"))
        .expect("a hide");
    assert!(up < hidden, "{last:?}");
    assert!(
        last.iter().any(|call| call.contains("reviews/9002")),
        "{last:?}"
    );
    assert!(with(&last, "DELETE").is_empty(), "{last:?}");
}

fn end_comment(s: &Sandbox, session: &str, file: &str) -> Run {
    prw(
        s,
        session,
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            file,
        ],
    )
}

#[test]
fn a_triage_note_from_an_earlier_pass_is_deleted_when_a_comment_review_carries_the_next() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, vec![]);
    one_line(&prw(
        &s,
        "s1",
        &[
            "review", "claim", "orders", "301", "--head", "h301", "--full",
        ],
    ));
    // a pass with no verdict posts the triage note as before
    let first = note(&s, "Nothing outstanding.");
    one_line(&prw(
        &s,
        "s1",
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "none",
            "--note",
            &first,
        ],
    ));
    let calls1 = calls(&s);
    assert_eq!(with(&calls1, "issues/301/comments").len(), 1, "{calls1:?}");
    assert!(with(&calls1, "event=COMMENT").is_empty(), "{calls1:?}");
    // the next pass ends with a comment verdict: one review, and the note is deleted
    one_line(&prw(
        &s,
        "s2",
        &[
            "review", "claim", "orders", "301", "--head", "h301", "--full",
        ],
    ));
    let second = note(&s, "Still fine.");
    one_line(&end_comment(&s, "s2", &second));
    let all = calls(&s);
    assert_eq!(with(&all, "event=COMMENT").len(), 1, "{all:?}");
    assert_eq!(
        with(&all, "issues/301/comments").len(),
        1,
        "no second note: {all:?}"
    );
    assert_eq!(
        with(&all, "issues/comments/7001 -X DELETE").len(),
        1,
        "{all:?}"
    );
}

#[test]
fn a_post_gh_refuses_is_exit_one_with_one_line_and_marks_nothing_and_the_lock_goes_at_the_next_tidy(
) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, vec![]);
    prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
    // GitHub refuses the final body
    let mut refusing = vec![
        json!({"args": ["api", &format!("{REVIEWS}/9001")], "stdout": "", "stderr": "422 Could not edit", "code": 1}),
    ];
    refusing.push(json!({"args": ["api", "repos/acme/orders/pulls/301"], "stdout": "open\th301\tann\tmain\n"}));
    s.world(&json!({"answers": refusing}).to_string());
    let file = note(&s, "Nothing outstanding.");
    let end = prw(
        &s,
        "s1",
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            &file,
        ],
    );
    let line = refused(&end);
    assert!(
        line.contains("422") && !line.to_lowercase().contains("pushed"),
        "{line}"
    );
    let seen = calls(&s);
    assert!(
        with(&seen, "issues/301/comments").is_empty() && with(&seen, "dismissals").is_empty(),
        "{seen:?}"
    );

    // marks nothing, and the claim is free
    one_line(&prw(
        &s,
        "s2",
        &["review", "claim", "orders", "301", "--head", "h301"],
    ));
    one_line(&prw(&s, "s2", &["review", "release", "orders", "301"]));

    // GitHub is back: the next tidy takes the lock off with its final body
    world(&s, vec![]);
    let before = writes(&s).len();
    one_line(&prw(&s, "s9", &["review", "tidy"]));
    let all = writes(&s);
    let after: Vec<&String> = all.iter().skip(before).collect();
    assert!(
        after[0].contains("reviews/9001 -X PUT")
            && body_of(after[0]).contains("Stopped at step 1 · not reviewed"),
        "{after:?}"
    );
    assert!(after[1].contains("reviews/9001/dismissals"), "{after:?}");
    one_line(&prw(&s, "s9", &["review", "tidy"]));
    assert_eq!(
        writes(&s).len(),
        before + 2,
        "a second tidy has nothing to do"
    );
}

#[test]
fn gh_going_past_its_limit_marks_nothing_and_frees_the_claim() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, vec![]);
    prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
    world(
        &s,
        vec![
            json!({"args": ["api", &format!("{REVIEWS}/9001")], "stdout": "{}", "sleep_ms": 3000}),
        ],
    );
    let file = note(&s, "Nothing outstanding.");
    let end = s.prw_with(
        &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_GH_LIMIT_MS", "300")],
        "",
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            &file,
        ],
    );
    refused(&end);
    world(&s, vec![]);
    one_line(&prw(
        &s,
        "s2",
        &["review", "claim", "orders", "301", "--head", "h301"],
    ));
    let again = prw(&s, "s3", &["review", "start-pass", "orders", "301"]);
    assert!(
        refused(&again).contains("s2"),
        "the head is not marked: only the claim stops it"
    );
}

#[test]
fn end_pass_answers_before_a_slow_posting_is_done_and_the_posting_goes_on() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s, vec![]);
    prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
    let slow = |path: &str| json!({"args": ["api", path], "stdout": "7001\n", "sleep_ms": 2500});
    world(
        &s,
        vec![
            slow(&format!("{REVIEWS}/9001")),
            slow(&format!("{REVIEWS}/9001/dismissals")),
            slow("repos/acme/orders/issues/301/comments"),
        ],
    );
    let file = note(&s, "Nothing outstanding.");
    let end = s.prw_with(
        &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_ANSWER_MS", "1500")],
        "",
        &[
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            &file,
        ],
    );
    assert_eq!(end.code, 0, "{}", end.err);
    // the answer is in while the three slow posting calls (7.5 s together) are not done
    assert!(
        !prw(&s, "s3", &["review", "status", "orders", "301"])
            .out
            .contains("reviewed h301"),
        "the answer waited for the posting"
    );
    assert!(end.out.contains("goes on"), "{}", end.out);
    let done = common::wait(|| {
        !with(&calls(&s), "event=COMMENT").is_empty()
            && prw(&s, "s3", &["review", "status", "orders", "301"])
                .out
                .contains("reviewed h301")
    });
    assert!(done, "{:?}", calls(&s));
}
