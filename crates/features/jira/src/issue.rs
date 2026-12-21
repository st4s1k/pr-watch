use chrono::{DateTime, FixedOffset};
use prw_core::jira::ticket::Comment;

pub struct Issue;

impl Issue {
    pub fn status_text_of(comment: &Comment) -> Option<String> {
        let text = comment.text().replace('*', "");
        text.trim_start_matches('#')
            .trim_start()
            .to_lowercase()
            .starts_with("status")
            .then_some(text)
    }
}

pub(crate) fn moment(text: &str) -> Option<DateTime<FixedOffset>> {
    let text = text.trim();
    DateTime::parse_from_rfc3339(text)
        .or_else(|_| DateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f%z"))
        .or_else(|_| DateTime::parse_from_rfc2822(text))
        .ok()
}

pub fn time(text: &str) -> Option<i64> {
    moment(text).map(|when| when.timestamp())
}

#[cfg(test)]
#[path = "tests/issue.rs"]
mod tests;
