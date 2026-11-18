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

const USAGE: &str = "prw review <claim|start-pass|heartbeat|ask|answer|searched|limit|threads|resolve|hide|post|end-pass|release|status|self-start|self-end|settle|conflict-start|conflict-end|checks-start|checks-end> <repo> <pr> ..., prw review resolve <repo> <thread-id> (the id from prw review threads), prw review tidy";

/// The words after `review`.
pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Pass<'a>> {
    match rest {
        ["tidy"] => Ok(Pass::Tidy),
        ["status", repo, pr] => Ok(Pass::Status { repo, pr }),
        ["resolve", _, number] if number.bytes().all(|b| b.is_ascii_digit()) => Err(usage(
            "prw review resolve wants a thread id from `prw review threads`, not a PR number: prw review resolve <repo> <thread-id>"
                .to_string(),
        )),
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
#[path = "tests/pass.rs"]
mod tests;
