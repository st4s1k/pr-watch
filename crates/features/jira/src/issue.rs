use chrono::{DateTime, FixedOffset};
use prw_core::jira::ticket::Comment;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::TicketKey;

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

    pub fn status_comment_on(
        board: &dyn TicketBoard,
        key: &TicketKey,
    ) -> Result<Option<Comment>, Fail> {
        Ok(board
            .comments(key)?
            .into_iter()
            .find(|comment| Self::status_text_of(comment).is_some()))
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
