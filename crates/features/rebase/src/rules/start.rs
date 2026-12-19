use prw_types::CommitSha;

#[derive(Debug, PartialEq, Eq)]
pub struct ParsedStart {
    pub head: String,
    pub onto: String,
    pub upstream: String,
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
        })
    }

    pub fn format_note(head: &str, onto: &CommitSha, upstream: &str) -> String {
        format!("{head} {onto} {upstream}")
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
