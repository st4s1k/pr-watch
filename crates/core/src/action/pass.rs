//! The words of a review session, `prw review <word> ...`, typed. Each is parsed once, by `Action::parse`. A call in
//! a shape no word of a pass takes parses into its own line (`Parsed`).
use super::{not_how, Parsed, Rest, Word};
use crate::wire::usage;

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
    /// `ask`, `answer`, `searched` or `limit`: a word of the pass's plan, with its own arguments.
    Plan {
        word: &'a str,
        more: Rest<'a>,
    },
    Threads,
    Hide(&'a str),
    Post(&'a str),
    Release,
    EndPass,
    Settle {
        finding: &'a str,
        verdict: &'a str,
        texts: Rest<'a>,
    },
    SelfStart,
    SelfEnd,
    ConflictStart,
    ConflictEnd,
    ChecksStart,
    ChecksEnd,
    Finish,
}

const USAGE: &str = "prw review <claim|start-pass|heartbeat|ask|answer|searched|limit|threads|resolve|hide|post|end-pass|release|status|self-start|self-end|settle|conflict-start|conflict-end|checks-start|checks-end> <repo> <pr> ..., prw review tidy";

/// The words after `review`.
pub(super) fn parse(rest: Rest<'_>) -> Parsed<Pass<'_>> {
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
fn step<'a>(word: &'a str, more: Rest<'a>) -> Parsed<PassMove<'a>> {
    Ok(match (word, more) {
        ("claim", []) => PassMove::Claim,
        ("start-pass", []) => PassMove::StartPass,
        ("heartbeat", []) => PassMove::Heartbeat,
        ("ask" | "answer" | "searched" | "limit", more) => PassMove::Plan { word, more },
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
        _ => {
            return Err(usage(format!(
                "that is not how prw review {word} is written: {USAGE}"
            )))
        }
    })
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
            parse(&["limit", "orders", "7"]),
            on_pr(Ok(PassMove::Plan {
                word: "limit",
                more: &[]
            }))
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
}
