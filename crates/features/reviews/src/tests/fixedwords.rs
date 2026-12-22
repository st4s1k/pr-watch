use prw_types::footer::Footer;

use crate::lock::OFF;
use crate::lockbody::{Ended, LockBody, Running, StopCause};
use crate::lockqa::{Plan, Question, Searched, Source};
use prw_settings::refs::Kind;

const MOMENT: i64 = 1_791_000_000;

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
            date: None,
            error: None,
            web: Some("https://github.com/o/r".into()),
            used: false,
        },
        Source {
            name: "platform library".into(),
            kind: Kind::Git,
            sha: String::new(),
            date: None,
            error: Some("no access to origin".into()),
            web: None,
            used: false,
        },
        Source {
            name: "team-notes".into(),
            kind: Kind::Docs,
            sha: "3fa91c2000000000".into(),
            date: None,
            error: None,
            web: None,
            used: false,
        },
        Source {
            name: "Architecture decisions".into(),
            kind: Kind::Confluence,
            sha: "12".into(),
            date: Some("2026-11-03".into()),
            error: None,
            web: Some("https://acme.atlassian.net/wiki/spaces/ENG/pages/123456".into()),
            used: false,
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
        again: false,
        no_approval: None,
    }
}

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

fn the_lock_and_the_verdict() -> Vec<(String, String, bool)> {
    let ticket_skipped = vec![(2, "no ticket".to_string())];
    let comments_skipped = vec![(5, "nothing posted".to_string())];
    let mut texts = vec![
        ("the running lock".to_string(), running_lock(""), true),
        (
            "the running lock, waiting".to_string(),
            running_lock("the ticket"),
            true,
        ),
        (
            "the finished lock".to_string(),
            LockBody::finished(&ended(&comments_skipped), &plan(), &repos()),
            true,
        ),
        ("the dismissal".to_string(), OFF.to_string(), false),
    ];
    for cause in StopCause::ALL {
        for again in [false, true] {
            let ended = Ended {
                again,
                ..ended(&ticket_skipped)
            };
            texts.push((
                format!("the stopped lock ({cause:?}, tried again: {again})"),
                LockBody::stopped(3, cause, &ended, &plan(), &repos()),
                true,
            ));
        }
    }
    texts
}

#[test]
fn every_text_the_lock_and_the_verdict_post_passes_the_writing_check() {
    for (name, text, marks) in the_lock_and_the_verdict() {
        check(&name, &text, marks);
    }
    check("the AI note", Footer::Short.text(), true);
    check("the inline AI note", Footer::Inline.text(), true);
}
