use prw_types::CommitSha;

use crate::start::Start;

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedStart {
    pub head: String,
    pub onto: String,
    pub upstream: String,
    pub solved: Option<CommitSha>,
}

pub struct StartRule;

impl StartRule {
    pub fn parse(kept: &str) -> Option<ParsedStart> {
        let mut words = kept.split_whitespace().map(String::from);
        let head = words.next()?;
        let onto = words.next()?;
        let upstream = words.next()?;
        Some(ParsedStart {
            head,
            onto,
            upstream,
            solved: words.next().and_then(|word| word.parse().ok()),
        })
    }

    pub fn format_note(head: &str, onto: &CommitSha, upstream: &str) -> String {
        format!("{head} {onto} {upstream}")
    }

    pub fn format_solved(start: &Start, solved: &CommitSha) -> String {
        let Start {
            head,
            onto,
            upstream,
            ..
        } = start;
        format!("{head} {onto} {upstream} {solved}")
    }

    pub fn base(upstream: &str) -> Option<&str> {
        upstream.strip_prefix("refs/remotes/origin/")
    }

    pub fn base_moved(resolved: Option<&CommitSha>, onto: &str) -> bool {
        resolved.map(CommitSha::as_str) != Some(onto)
    }
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
