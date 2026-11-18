//! The texts PR Watch posts itself on GitHub pass the writing check: no sentence over 25 words and no AI tell, by the
//! writing-std skill. Each is built here with sample values, and every sample is short and plain, so a failure points
//! at the fixed words and not at the sample. The marks DECISIONS sets are allowed (unslop 18 and 33) in the lock, for the
//! ✅ ❌ ⏳ ⚪ of the questions fold ("The lock shows the review's questions"), and in the AI notes, for the 🤖 ("The
//! review session's words are prw's"). Session words (questions and answers), exports, instruction files and installed
//! skills are not fixed text and are not checked.
use prw_core::footer::Footer;

use crate::lock::OFF;
use crate::lockbody::{Ended, LockBody, Running};
use crate::lockqa::{Plan, Question, Searched, Source};
use prw_settings::refs::Kind;

const MOMENT: i64 = 1_791_000_000;

/// Fails on a sentence over 25 words or on any AI tell. `marks`: the marks DECISIONS sets are allowed (unslop 18, 33).
fn check(name: &str, text: &str, marks: bool) {
    let (lines, _) = prw_writing::Check { path: name, text }.report();
    let set_by_decisions =
        |line: &String| marks && (line.contains(": unslop 18:") || line.contains(": unslop 33:"));
    let problems: Vec<&String> = lines[..lines.len() - 1]
        .iter()
        .filter(|line| !set_by_decisions(line))
        .collect();
    assert!(
        problems.is_empty(),
        "{name} fails the writing check:\n{}\n\nthe text:\n{text}",
        lines.join("\n")
    );
}

fn plan() -> Plan {
    let question = |q: &str, ok, link: Option<&str>| Question {
        q: q.into(),
        source: "AC 1".into(),
        ok,
        answer: "Yes, two months ahead.".into(),
        link: link.map(str::to_string),
    };
    Plan {
        questions: vec![
            question("Does it keep the months ahead?", Some(true), None),
            question(
                "Does it lock the row?",
                Some(false),
                Some("https://github.example/o/r/pull/97#discussion_r1"),
            ),
            question("Does it log the order?", None, None),
        ],
        searched: Some(Searched {
            files: 3,
            lines: 32,
            found: 2,
            earlier: "Both earlier comments are fixed.".into(),
        }),
        limits: vec!["The `test` check was still running.".into()],
    }
}

fn repos() -> Vec<Source> {
    vec![
        Source {
            name: "architecture".into(),
            kind: Kind::Git,
            sha: "a1b2c3d0000000".into(),
            error: None,
            web: Some("https://github.com/o/r".into()),
        },
        Source {
            name: "platform library".into(),
            kind: Kind::Git,
            sha: String::new(),
            error: Some("no access to origin".into()),
            web: None,
        },
        Source {
            name: "team-notes".into(),
            kind: Kind::Docs,
            sha: "3fa91c2000000000".into(),
            error: None,
            web: None,
        },
    ]
}

fn ended(skipped: &[(usize, String)]) -> Ended<'_> {
    Ended {
        head: "206fde1000000000",
        comments: Some(1),
        skipped,
        at: MOMENT,
        goes_on: Some(MOMENT + 3600),
        no_approval: None,
    }
}

/// The running lock at step 3 with Ticket skipped, waiting for `waiting` (nothing when empty).
fn running_lock(waiting: &str) -> String {
    let skips = vec![(2, "no ticket".to_string())];
    let pass = Running {
        step: 3,
        detail: "reading the code, 1 of 2 files",
        waiting,
        skips: &skips,
        minutes: 4,
    };
    LockBody::running(&pass, &plan(), &repos(), MOMENT)
}

/// The lock's texts, each built with sample values.
fn the_lock_and_the_verdict() -> Vec<(&'static str, String, bool)> {
    let ticket_skipped = vec![(2, "no ticket".to_string())];
    let comments_skipped = vec![(5, "nothing posted".to_string())];
    vec![
        ("the running lock", running_lock(""), true),
        (
            "the running lock, waiting",
            running_lock("the ticket"),
            true,
        ),
        (
            "the finished lock",
            LockBody::finished(&ended(&comments_skipped), &plan(), &repos()),
            true,
        ),
        (
            "the stopped lock",
            LockBody::stopped(3, &ended(&ticket_skipped), &plan(), &repos()),
            true,
        ),
        ("the dismissal", OFF.to_string(), false),
    ]
}

#[test]
fn every_text_the_lock_and_the_verdict_post_passes_the_writing_check() {
    for (name, text, marks) in the_lock_and_the_verdict() {
        check(name, &text, marks);
    }
    // DECISIONS sets the AI note and its inline twin; they carry the 🤖 mark the check would flag (unslop 18).
    check("the AI note", Footer::Short.text(), true);
    check("the inline AI note", Footer::Inline.text(), true);
}
