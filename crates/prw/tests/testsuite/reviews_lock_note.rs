//! The review's note on the PR, end to end: `prw` runs as a program with the fake gh. The lock says its result in
//! words, the time in UTC and the reader's own zone, the stepper, what the review checked and the open list of the six
//! steps, while it runs and once it ended. The finished note is compared with `shapes/review_note_2026_10_29.md`
//! (DECISIONS: the review lock shows its six steps as rows).
use crate::common;

use common::ghworld::{answer, no_threads};
use common::PRW;
use serde_json::json;
use testkit::{Run, Sandbox};

const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
const HEAD: &str = "206fde1000000000000000000000000000000000";
const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";
const BAR: &str = "\\color{#8c959f}{\\rule{72px}{6px}}";

fn sandbox() -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls/301"], &[], format!("open\t{HEAD}\tann\tmain\n")),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
            no_threads(),
        ]})
        .to_string(),
    );
    s
}

/// A `prw review` word of session `s1`, at 2026-10-29 15:09 UTC in a zone two hours ahead.
fn prw(s: &Sandbox, words: &[&str]) -> Run {
    let env = [
        ("PR_WATCH_BACKGROUND", "s1"),
        ("PRW_NOW", "2026-10-29T15:09:00Z"),
        ("PRW_ZONE_OFFSET_MINUTES", "120"),
    ];
    let mut all = vec!["review"];
    all.extend(words);
    s.prw_with(&env, "", &all)
}

fn ok(run: &Run) -> String {
    assert_eq!(run.code, 0, "{}", run.err);
    run.out.trim().to_string()
}

/// The last body written to the lock (review 9001) and the body of the first call that created it.
fn bodies(s: &Sandbox) -> Vec<String> {
    s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| {
            call.contains("reviews/9001 -X PUT") || call.contains("event=REQUEST_CHANGES")
        })
        .map(|call| {
            let rest = &call[call.find("body=").expect("a body") + 5..];
            rest.split(" -f ").next().unwrap().to_string()
        })
        .collect()
}

fn last_body(s: &Sandbox) -> String {
    bodies(s).pop().expect("a lock body")
}

#[test]
fn the_finished_note_comes_back_whole_as_rows() {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    ok(&prw(
        &s,
        &[
            "heartbeat",
            "orders",
            "301",
            "--step",
            "3",
            "--skip",
            "2=no ticket",
            "--skip",
            "4=nothing found",
        ],
    ));
    ok(&prw(
        &s,
        &[
            "ask",
            "orders",
            "301",
            "AC 1",
            "Does it keep the months ahead?",
        ],
    ));
    ok(&prw(
        &s,
        &[
            "answer",
            "orders",
            "301",
            "1",
            "yes",
            "Yes: 2 months ahead.",
        ],
    ));
    ok(&prw(
        &s,
        &[
            "searched",
            "orders",
            "301",
            "16",
            "503",
            "0",
            "No earlier comment touches these.",
        ],
    ));
    ok(&prw(
        &s,
        &[
            "limit",
            "orders",
            "301",
            "The `test` check was still running.",
        ],
    ));
    ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "6"]));
    ok(&prw(
        &s,
        &[
            "end-pass",
            "orders",
            "301",
            "--head",
            HEAD,
            "--verdict",
            "none",
        ],
    ));

    let gold = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/testsuite/shapes/review_note_2026_10_29.md"),
    )
    .unwrap();
    let body = last_body(&s);
    let rest = body
        .strip_prefix(gold.trim_end())
        .unwrap_or_else(|| panic!("not the golden note:\n{body}"));
    assert_eq!(rest.trim(), SHORT, "only the footer follows the note");
}

#[test]
fn while_it_runs_the_note_has_its_words_the_bar_the_questions_and_the_time_in_two_zones() {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    let first = last_body(&s);
    assert!(
        first.starts_with("**Reviewing** · step 1 of 6 · under 1 min\n\n$`\\begin{array}{llllll}"),
        "{first}"
    );
    assert!(
        !first.contains("What the review"),
        "no question yet, no fold:\n{first}"
    );
    assert!(
        first.contains("Updated 15:09 UTC (17:09 GMT+2)."),
        "{first}"
    );

    ok(&prw(&s, &["ask", "orders", "301", "AC 1", "Does it lock?"]));
    ok(&prw(
        &s,
        &[
            "ask",
            "orders",
            "301",
            "ticket, Logs",
            "Does it log List<Order> for $5?",
        ],
    ));
    ok(&prw(
        &s,
        &[
            "heartbeat",
            "orders",
            "301",
            "--step",
            "2",
            "--detail",
            "reading the code, 1 of 2 files",
            "--skip",
            "2=no ticket",
        ],
    ));
    let body = last_body(&s);
    assert!(
        body.starts_with(
            "**Reviewing** · step 3 of 6 · reading the code, 1 of 2 files · under 1 min · Ticket skipped (no ticket)\n\n$`\\begin{array}{llllll}"
        ),
        "a skipped step counts as the next one:\n{body}"
    );
    assert_eq!(
        body.matches(BAR).count(),
        4,
        "Ticket skipped and three to come:\n{body}"
    );
    assert!(
        body.contains("<summary><b>What the review is checking</b> · 2 questions so far</summary>"),
        "{body}"
    );
    assert!(
        body.contains("⏳ **Does it lock?** · AC 1 · checking now"),
        "{body}"
    );
    assert!(
        body.contains("⏳ **Does it log List&lt;Order&gt; for &#36;5?** · ticket, Logs"),
        "{body}"
    );

    ok(&prw(
        &s,
        &[
            "answer",
            "orders",
            "301",
            "1",
            "no",
            "No: @Transactional is missing.",
            "https://github.example/o/r/pull/97#discussion_r1",
        ],
    ));
    ok(&prw(&s, &["heartbeat", "orders", "301"]));
    let body = last_body(&s);
    assert!(
        body.contains(
            "⏳ **Does it log List&lt;Order&gt; for &#36;5?** · ticket, Logs · checking now"
        ),
        "the next open one:\n{body}"
    );
    assert!(
        body.contains("❌ **Does it lock?** · AC 1\nNo: @\u{2060}Transactional is missing. [See the comment](https://github.example/o/r/pull/97#discussion_r1)."),
        "{body}"
    );
}

#[test]
fn a_step_that_waits_for_someone_is_amber_with_what_it_waits_for() {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    ok(&prw(
        &s,
        &[
            "heartbeat",
            "orders",
            "301",
            "--step",
            "3",
            "--detail",
            "starting",
            "--waiting",
            "the ticket",
        ],
    ));
    let body = last_body(&s);
    assert!(
        body.starts_with("**Reviewing** · step 3 of 6 · starting · under 1 min  \n⏳ **Waiting for:** the ticket\n\n$`"),
        "{body}"
    );
    assert!(
        body.contains("\\color{#bf8700}{\\textsf{Code}}") && !body.contains("\\color{#0969da}"),
        "{body}"
    );
}

#[test]
fn a_finished_note_with_comments_and_no_plan_has_the_count_and_no_fold() {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    let file = s.home().join("findings.json");
    std::fs::write(
        &file,
        json!({"body": "", "comments": [{"path": "a.rs", "line": 4, "body": "Rename."}]})
            .to_string(),
    )
    .unwrap();
    ok(&prw(
        &s,
        &[
            "heartbeat",
            "orders",
            "301",
            "--step",
            "4",
            "--skip",
            "2=no ticket",
        ],
    ));
    ok(&prw(&s, &["post", "orders", "301", file.to_str().unwrap()]));
    ok(&prw(
        &s,
        &[
            "end-pass",
            "orders",
            "301",
            "--head",
            HEAD,
            "--verdict",
            "comment",
        ],
    ));
    let body = last_body(&s);
    assert!(body.starts_with("**Reviewed** 206fde1 · 1 comment · 1 step skipped · finished 15:09 UTC (17:09 GMT+2)\n\n$`"), "{body}");
    assert!(
        !body.contains("<details>"),
        "no question, no search, no limit: no fold:\n{body}"
    );
}

#[test]
fn a_finding_posted_in_the_review_body_is_not_nothing_to_fix() {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    let file = s.home().join("findings.json");
    std::fs::write(
        &file,
        json!({"body": "The retry loop never stops.", "comments": []}).to_string(),
    )
    .unwrap();
    ok(&prw(&s, &["post", "orders", "301", file.to_str().unwrap()]));
    ok(&prw(
        &s,
        &[
            "end-pass",
            "orders",
            "301",
            "--head",
            HEAD,
            "--verdict",
            "comment",
        ],
    ));
    let body = last_body(&s);
    assert!(!body.contains("nothing to fix"), "{body}");
    assert!(
        body.starts_with("**Reviewed** 206fde1 · 1 comment"),
        "{body}"
    );
}

#[test]
fn the_plan_words_refuse_what_does_not_fit() {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    ok(&prw(&s, &["ask", "orders", "301", "AC 1", "Does it lock?"]));
    let words: [&[&str]; 4] = [
        &["answer", "orders", "301", "9", "yes", "x"],
        &["answer", "orders", "301", "1", "maybe", "x"],
        &["searched", "orders", "301", "3", "32", "2", "1"],
        &["limit", "orders", "301"],
    ];
    for word in words {
        let run = prw(&s, word);
        assert_eq!(
            (run.code, run.err.lines().count()),
            (2, 1),
            "{word:?}: {} {}",
            run.out,
            run.err
        );
    }
    ok(&prw(
        &s,
        &[
            "searched",
            "orders",
            "301",
            "3",
            "32",
            "2",
            "both earlier comments fixed",
        ],
    ));
    ok(&prw(&s, &["searched", "orders", "301", "3", "32", "0"]));
    ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "3"]));
    let body = last_body(&s);
    assert!(
        body.contains(
            "✅ Read all 3 changed files, 32 lines, for anything else, and found nothing new."
        ),
        "{body}"
    );
    assert!(
        !body.contains("both earlier"),
        "with no earlier line, no second line:\n{body}"
    );
}

const GREEN: &str = "#2da44e";

/// A pass at step 3 whose lock body is the last one written after `end` ran.
fn ended_early(end: &[&str]) -> String {
    let s = sandbox();
    ok(&prw(&s, &["start-pass", "orders", "301"]));
    ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "3"]));
    ok(&prw(&s, end));
    last_body(&s)
}

fn assert_stopped_at_three(body: &str) {
    assert!(
        body.starts_with("**Stopped at step 3 · not reviewed**"),
        "{body}"
    );
    assert!(!body.contains("Reviewed"), "{body}");
    assert!(!body.contains("nothing to fix"), "{body}");
    assert!(
        body.contains("**Comments** · posts one comment") && !body.contains("nothing posted"),
        "steps after the stop are to come, not skipped:\n{body}"
    );
    assert_eq!(
        body.matches(GREEN).count() / 2,
        2,
        "only Lock and Ticket are green (a bar and a name each):\n{body}"
    );
}

#[test]
fn a_pass_ended_with_no_mark_says_where_it_stopped_and_is_not_reviewed() {
    assert_stopped_at_three(&ended_early(&[
        "end-pass",
        "orders",
        "301",
        "--head",
        HEAD,
        "--no-mark",
    ]));
}

#[test]
fn a_released_pass_says_where_it_stopped_and_is_not_reviewed() {
    assert_stopped_at_three(&ended_early(&["release", "orders", "301"]));
}
