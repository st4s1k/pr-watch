//! The words of a review session, `prw review <word> ...`, typed. Each is parsed once, by `Action::parse`. A call in
//! a shape no word of a pass takes parses into its own line (`Parsed`), and so does a word of the pass's plan.
use super::{not_how, Parsed, Word};
use crate::wire::{usage, Failure};

/// A word of a review session.
#[derive(Debug, PartialEq, Eq)]
pub enum Pass<'a> {
    Tidy,
    Status {
        repo: &'a str,
        pr: &'a str,
    },
    Resolve {
        repo: &'a str,
        thread: &'a str,
    },
    /// `<word> <repo> <pr> ...`, a word only a review session says. The PR stays as it was said: the settings name
    /// its repo. A word or a shape that is none of a pass's is said after the repo, the PR and the session are
    /// checked, so it is parsed apart.
    OnPr {
        repo: &'a str,
        pr: &'a str,
        step: Parsed<PassMove<'a>>,
    },
}

/// What a review session says about its PR.
#[derive(Debug, PartialEq, Eq)]
pub enum PassMove<'a> {
    Claim,
    StartPass,
    Heartbeat,
    /// `ask`, `answer`, `searched` or `limit`: a word of the pass's plan. A wrong shape is said after the plan is
    /// read, so it is parsed apart.
    Plan(Parsed<PlanWord<'a>>),
    Threads,
    Hide(&'a str),
    Post(&'a str),
    Release,
    EndPass,
    Settle {
        finding: &'a str,
        verdict: &'a str,
        texts: &'a [&'a str],
    },
    SelfStart,
    SelfEnd,
    ConflictStart,
    ConflictEnd,
    ChecksStart,
    ChecksEnd,
    Finish,
}

/// A word of the pass's plan: what the review checked.
#[derive(Debug, PartialEq, Eq)]
pub enum PlanWord<'a> {
    Ask {
        source: &'a str,
        question: &'a str,
    },
    /// `answer <n> yes|no <answer> [<comment link>]`: question `n`, counted from 1.
    Answer {
        n: usize,
        ok: bool,
        words: &'a str,
        link: Option<&'a str>,
    },
    /// `searched <files> <lines> <found> [<earlier comments, one line>]`.
    Searched {
        files: usize,
        lines: usize,
        found: usize,
        earlier: Option<&'a str>,
    },
    Limit(&'a str),
}

impl PlanWord<'_> {
    /// How the plan's words are written. Its owner ends its own line with it too, for a question that is not there.
    pub const USAGE: &'static str = "prw review ask <repo> <pr> <source> <question>, answer <repo> <pr> <n> yes|no <answer> [<comment link>], searched <repo> <pr> <files> <lines> <found> [<earlier comments, one line>], limit <repo> <pr> <what was not checked>";
}

const USAGE: &str = "prw review <claim|start-pass|heartbeat|ask|answer|searched|limit|threads|resolve|hide|post|end-pass|release|status|self-start|self-end|settle|conflict-start|conflict-end|checks-start|checks-end> <repo> <pr> ..., prw review tidy";

/// The words after `review`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Pass<'a>> {
    match rest {
        ["tidy"] => Ok(Pass::Tidy),
        ["status", repo, pr] => Ok(Pass::Status { repo, pr }),
        ["resolve", repo, thread] => Ok(Pass::Resolve { repo, thread }),
        [word, repo, pr, more @ ..] => Ok(Pass::OnPr {
            repo,
            pr,
            step: step(word, more),
        }),
        _ => Err(not_how(Word::Review, USAGE)),
    }
}

/// The word of a pass about its PR, with the words after `<repo> <pr>`.
fn step<'a>(word: &'a str, more: &'a [&'a str]) -> Parsed<PassMove<'a>> {
    Ok(match (word, more) {
        ("claim", []) => PassMove::Claim,
        ("start-pass", []) => PassMove::StartPass,
        ("heartbeat", []) => PassMove::Heartbeat,
        ("ask" | "answer" | "searched" | "limit", more) => PassMove::Plan(plan(word, more)),
        ("threads", []) => PassMove::Threads,
        ("hide", [review]) => PassMove::Hide(review),
        ("post", [file]) => PassMove::Post(file),
        ("release", []) => PassMove::Release,
        ("end-pass", []) => PassMove::EndPass,
        ("settle", [finding, verdict, texts @ ..]) => PassMove::Settle {
            finding,
            verdict,
            texts,
        },
        ("self-start", []) => PassMove::SelfStart,
        ("self-end", []) => PassMove::SelfEnd,
        ("conflict-start", []) => PassMove::ConflictStart,
        ("conflict-end", []) => PassMove::ConflictEnd,
        ("checks-start", []) => PassMove::ChecksStart,
        ("checks-end", []) => PassMove::ChecksEnd,
        ("finish", []) => PassMove::Finish,
        _ => return Err(not_how_said(word, USAGE)),
    })
}

/// The line of the review word `word` in a shape it does not take, with `how` its words are written.
fn not_how_said(word: &str, how: &str) -> Failure {
    usage(format!(
        "that is not how prw review {word} is written: {how}"
    ))
}

/// A word of the pass's plan, with the words after `<repo> <pr>`.
fn plan<'a>(word: &'a str, more: &'a [&'a str]) -> Parsed<PlanWord<'a>> {
    Ok(match (word, more) {
        ("ask", [source, question]) => PlanWord::Ask { source, question },
        ("answer", [n, ok @ ("yes" | "no"), words, link @ ..]) if link.len() <= 1 => {
            PlanWord::Answer {
                n: number(n)?,
                ok: *ok == "yes",
                words,
                link: link.first().copied(),
            }
        }
        ("searched", [files, lines, found, earlier @ ..])
            if earlier.len() <= 1 && !earlier.iter().any(|one| number(one).is_ok()) =>
        {
            PlanWord::Searched {
                files: number(files)?,
                lines: number(lines)?,
                found: number(found)?,
                earlier: earlier.first().copied(),
            }
        }
        ("limit", [words]) => PlanWord::Limit(words),
        _ => return Err(not_how_said(word, PlanWord::USAGE)),
    })
}

/// A count or a question's number, as the plan's words say it.
fn number(text: &str) -> Parsed<usize> {
    text.trim()
        .parse()
        .map_err(|_| usage(format!("{text} is not a number: {}", PlanWord::USAGE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_pr(step: Parsed<PassMove<'_>>) -> Parsed<Pass<'_>> {
        Ok(Pass::OnPr {
            repo: "orders",
            pr: "7",
            step,
        })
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
        assert_eq!(parse(&["claim", "orders", "7"]), on_pr(Ok(PassMove::Claim)));
        assert_eq!(
            parse(&["post", "orders", "7", "review.json"]),
            on_pr(Ok(PassMove::Post("review.json")))
        );
        assert_eq!(
            parse(&["limit", "orders", "7", "the tests"]),
            on_pr(Ok(PassMove::Plan(Ok(PlanWord::Limit("the tests")))))
        );
        assert_eq!(
            parse(&["settle", "orders", "7", "F1", "agree", "it", "is"]),
            on_pr(Ok(PassMove::Settle {
                finding: "F1",
                verdict: "agree",
                texts: &["it", "is"]
            }))
        );
    }

    #[test]
    fn a_wrong_shape_parses_into_its_line_and_a_wrong_word_on_a_pr_into_one_said_after_the_checks()
    {
        for rest in [&[][..], &["tidy", "more"], &["claim", "orders"]] {
            assert_eq!(
                parse(rest),
                Err(usage(format!(
                    "that is not how prw review is written: {USAGE}"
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
                on_pr(Err(usage(format!(
                    "that is not how prw review {word} is written: {USAGE}"
                )))),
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
            // a fourth number is a count too many, not the earlier comments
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
                    "that is not how prw review {word} is written: {}",
                    PlanWord::USAGE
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
                    PlanWord::USAGE
                ))),
                "{rest:?}"
            );
        }
    }
}
