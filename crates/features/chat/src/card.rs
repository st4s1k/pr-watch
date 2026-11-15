//! The card of a chat: the tickets, PRs and sessions it is made of, and whether a session is one of them.
use prw_sessions::record::Record;

/// What the card is made of, given by the use: the tickets whose sessions are the story's, the PRs whose fix and review
/// sessions are the card's, and the sessions it names itself.
#[derive(Default)]
pub struct Card {
    pub keys: Vec<String>,
    pub prs: Vec<String>,
    pub ids: Vec<String>,
}

impl Card {
    /// Whether the record is one of the card's sessions.
    pub(crate) fn holds(&self, record: &Record) -> bool {
        self.ids.contains(&record.id)
            || (!record.key.is_empty() && self.keys.contains(&record.key))
            || (!record.pr.is_empty() && self.prs.contains(&record.pr))
    }
}
