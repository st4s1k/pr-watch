use super::*;
use prw_types::binary::Binary;

fn on_pr(step: Parsed<PassMove<'_>>) -> Pass<'_> {
    Pass::OnPr {
        repo: "orders",
        pr: "7",
        step,
    }
}

#[test]
fn a_word_of_a_pass_parses_into_its_pr_as_said_and_its_own_fields() {
    assert_eq!(parse(&["tidy"]), Ok(Pass::Tidy));
    assert_eq!(
        parse(&["status", "orders", "7"]),
        Ok(Pass::Status {
            repo: "orders",
            pr: "7"
        })
    );
    assert_eq!(
        parse(&["resolve", "orders", "T_1"]),
        Ok(Pass::Resolve {
            repo: "orders",
            thread: "T_1"
        })
    );
    assert_eq!(
        parse(&["reply", "orders", "7", "T_1", "r.md"]),
        Ok(Pass::Reply {
            repo: "orders",
            pr: "7",
            thread: "T_1",
            file: "r.md"
        })
    );
    assert_eq!(
        parse(&["claim", "orders", "7"]),
        Ok(on_pr(Ok(PassMove::Claim)))
    );
    assert_eq!(
        parse(&["post", "orders", "7", "review.json"]),
        Ok(on_pr(Ok(PassMove::Post("review.json"))))
    );
    assert_eq!(
        parse(&["limit", "orders", "7", "the tests"]),
        Ok(on_pr(Ok(PassMove::Plan(Ok(PlanWord::Limit("the tests"))))))
    );
    assert_eq!(
        parse(&["settle", "orders", "7", "F1", "agree", "it", "is"]),
        Ok(on_pr(Ok(PassMove::Settle {
            finding: "F1",
            verdict: "agree",
            texts: &["it", "is"]
        })))
    );
}

#[test]
fn resolve_with_a_pr_number_says_it_wants_a_thread_id_and_the_usage_names_its_form() {
    let Err(failure) = parse(&["resolve", "orders", "7"]) else {
        panic!("a number is not a thread id");
    };
    assert_eq!(
        failure,
        usage(
            "ticket-workflow review resolve wants a thread id from `ticket-workflow review threads`, not a PR number: ticket-workflow review resolve <repo> <thread-id>"
                .to_string()
        )
    );
    assert!(USAGE.contains("resolve <repo> <thread-id>"), "{USAGE}");
}

#[test]
fn a_wrong_shape_parses_into_its_line_and_a_wrong_word_on_a_pr_into_one_said_after_the_checks() {
    for rest in [&[][..], &["tidy", "more"], &["claim", "orders"]] {
        assert_eq!(
            parse(rest),
            Err(usage(format!(
                "that is not how ticket-workflow review is written: {}",
                Binary::said(USAGE)
            ))),
            "{rest:?}"
        );
    }
    for (rest, word) in [
        (&["claim", "orders", "7", "more"][..], "claim"),
        (&["status", "orders", "7", "more"], "status"),
        (&["approve", "orders", "7"], "approve"),
    ] {
        assert_eq!(
            parse(rest),
            Ok(on_pr(Err(usage(format!(
                "that is not how ticket-workflow review {word} is written: {}",
                Binary::said(USAGE)
            ))))),
            "{rest:?}"
        );
    }
}

fn planned<'a>(rest: &'a [&'a str]) -> Parsed<PlanWord<'a>> {
    match parse(rest) {
        Ok(Pass::OnPr {
            step: Ok(PassMove::Plan(said)),
            ..
        }) => said,
        other => panic!("{rest:?} is no word of the plan: {other:?}"),
    }
}

#[test]
fn a_word_of_the_plan_parses_into_its_own_fields_with_its_numbers_read() {
    assert_eq!(
        planned(&["ask", "orders", "7", "AC 1", "Does it lock?"]),
        Ok(PlanWord::Ask {
            source: "AC 1",
            question: "Does it lock?"
        })
    );
    assert_eq!(
        planned(&["answer", "orders", "7", " 2", "no", "It does not."]),
        Ok(PlanWord::Answer {
            n: 2,
            ok: false,
            words: "It does not.",
            link: None
        })
    );
    assert_eq!(
        planned(&[
            "answer",
            "orders",
            "7",
            "1",
            "yes",
            "It does.",
            "https://x/1"
        ]),
        Ok(PlanWord::Answer {
            n: 1,
            ok: true,
            words: "It does.",
            link: Some("https://x/1")
        })
    );
    assert_eq!(
        planned(&["searched", "orders", "7", "3", "32", "0"]),
        Ok(PlanWord::Searched {
            files: 3,
            lines: 32,
            found: 0,
            earlier: None
        })
    );
    assert_eq!(
        planned(&["searched", "orders", "7", "3", "32", "2", "both fixed"]),
        Ok(PlanWord::Searched {
            files: 3,
            lines: 32,
            found: 2,
            earlier: Some("both fixed")
        })
    );
}

#[test]
fn a_word_of_the_plan_in_a_wrong_shape_parses_into_its_line_and_a_wrong_number_into_its_own() {
    for (rest, word) in [
        (&["ask", "orders", "7", "AC 1"][..], "ask"),
        (&["answer", "orders", "7", "1", "maybe", "x"], "answer"),
        (
            &["answer", "orders", "7", "1", "yes", "x", "link", "more"],
            "answer",
        ),
        (
            &["searched", "orders", "7", "3", "32", "2", "1"],
            "searched",
        ),
        (&["searched", "orders", "7", "3", "32"], "searched"),
        (&["limit", "orders", "7"], "limit"),
    ] {
        assert_eq!(
            planned(rest),
            Err(usage(format!(
                "that is not how ticket-workflow review {word} is written: {}",
                Binary::said(PlanWord::USAGE)
            ))),
            "{rest:?}"
        );
    }
    for (rest, text) in [
        (&["answer", "orders", "7", "one", "yes", "x"][..], "one"),
        (&["searched", "orders", "7", "3", "many", "x"], "many"),
    ] {
        assert_eq!(
            planned(rest),
            Err(usage(format!(
                "{text} is not a number: {}",
                Binary::said(PlanWord::USAGE)
            ))),
            "{rest:?}"
        );
    }
}
