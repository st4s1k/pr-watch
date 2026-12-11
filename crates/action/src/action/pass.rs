use super::{not_how, Parsed, Word};
use prw_types::binary::Binary;
use prw_types::failure::{usage, Failure};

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
    Reply {
        repo: &'a str,
        pr: &'a str,
        thread: &'a str,
        file: &'a str,
    },
    OnPr {
        repo: &'a str,
        pr: &'a str,
        step: Parsed<PassMove<'a>>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum PassMove<'a> {
    Claim,
    StartPass,
    Heartbeat,
    Plan(Parsed<PlanWord<'a>>),
    Threads,
    Hide(&'a str),
    Post(&'a str),
    Edit {
        comment: &'a str,
        file: &'a str,
    },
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

#[derive(Debug, PartialEq, Eq)]
pub enum PlanWord<'a> {
    Ask {
        source: &'a str,
        question: &'a str,
    },
    Answer {
        n: usize,
        ok: bool,
        words: &'a str,
        link: Option<&'a str>,
    },
    Searched {
        files: usize,
        lines: usize,
        found: usize,
        earlier: Option<&'a str>,
    },
    Limit(&'a str),
}

impl PlanWord<'_> {
    pub const USAGE: &'static str = "{bin} review ask <repo> <pr> <source> <question>, answer <repo> <pr> <n> yes|no <answer> [<comment link>], searched <repo> <pr> <files> <lines> <found> [<earlier comments, one line>], limit <repo> <pr> <what was not checked>";
}

const USAGE: &str = "{bin} review <claim|start-pass|heartbeat|ask|answer|searched|limit|threads|resolve|reply|hide|post|edit|end-pass|release|status|self-start|self-end|settle|conflict-start|conflict-end|checks-start|checks-end> <repo> <pr> ..., {bin} review resolve <repo> <thread-id> (the id from {bin} review threads), {bin} review tidy";

pub(super) fn parse<'a>(rest: &'a [&'a str]) -> Parsed<Pass<'a>> {
    match rest {
        ["tidy"] => Ok(Pass::Tidy),
        ["status", repo, pr] => Ok(Pass::Status { repo, pr }),
        ["resolve", _, number] if number.bytes().all(|b| b.is_ascii_digit()) => Err(usage(Binary::said(
            "{bin} review resolve wants a thread id from `{bin} review threads`, not a PR number: {bin} review resolve <repo> <thread-id>",
        ))),
        ["resolve", repo, thread] => Ok(Pass::Resolve { repo, thread }),
        ["reply", repo, pr, thread, file] => Ok(Pass::Reply {
            repo,
            pr,
            thread,
            file,
        }),
        [word, repo, pr, more @ ..] => Ok(Pass::OnPr {
            repo,
            pr,
            step: step(word, more),
        }),
        _ => Err(not_how(Word::Review, USAGE)),
    }
}

fn step<'a>(word: &'a str, more: &'a [&'a str]) -> Parsed<PassMove<'a>> {
    Ok(match (word, more) {
        ("claim", []) => PassMove::Claim,
        ("start-pass", []) => PassMove::StartPass,
        ("heartbeat", []) => PassMove::Heartbeat,
        ("ask" | "answer" | "searched" | "limit", more) => PassMove::Plan(plan(word, more)),
        ("threads", []) => PassMove::Threads,
        ("hide", [review]) => PassMove::Hide(review),
        ("post", [file]) => PassMove::Post(file),
        ("edit", [comment, file]) => PassMove::Edit { comment, file },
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

fn not_how_said(word: &str, how: &str) -> Failure {
    usage(format!(
        "that is not how {} review {word} is written: {}",
        Binary::name(),
        Binary::said(how)
    ))
}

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

fn number(text: &str) -> Parsed<usize> {
    text.trim().parse().map_err(|_| {
        usage(format!(
            "{text} is not a number: {}",
            Binary::said(PlanWord::USAGE)
        ))
    })
}

#[cfg(test)]
#[path = "tests/pass.rs"]
mod tests;
