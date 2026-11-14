//! Your claims on tickets, read by every job that would start on a ticket's PRs: a claim (`ticket-claim`, {by, at}) says
//! you are on the ticket, so PR Watch keeps off it. Writing the claim is the ticket flow's (`prw claim-ticket`).
use serde_json::Value;

use crate::keep;
use crate::store::Connection;

/// The note a claim is kept as (key: the ticket).
pub const NOTE: &str = "ticket-claim";
/// The kept read of your tickets, where a subtask names its story.
pub const READ: &str = "tickets-read";

/// The claim kept on `key` itself: {by, at}.
pub fn kept(conn: &Connection, key: &str) -> Option<Value> {
    serde_json::from_str(&keep::note_get(conn, NOTE, key).ok().flatten()?).ok()
}

/// Every row of a read, yours then the family's.
pub fn rows(read: &Value) -> impl Iterator<Item = &Value> {
    ["rows", "family"]
        .iter()
        .flat_map(|name| read[name].as_array().into_iter().flatten())
}

/// The story a ticket belongs to: its parent, only when the ticket is a real subtask. A Task under an epic is a lone
/// ticket, as in the old app's `search.story`.
pub fn story_in(row: &Value) -> Option<&str> {
    row["parent"]["key"]
        .as_str()
        .filter(|_| row["subtask"] == true)
}

/// The story of a real subtask in the kept read of your tickets; none for a Task under an epic.
pub fn story_of(conn: &Connection, key: &str) -> Option<String> {
    let read = Claims(conn).read()?;
    let story = rows(&read)
        .find(|row| row["key"] == key)
        .and_then(story_in)
        .map(String::from);
    story
}

/// The title number of a subtask's story ("ORD-028" in "ORD-028: Orders Retention"): the word the ticket board puts in the
/// name of the session it opens for the story.
pub fn story_label(conn: &Connection, key: &str) -> Option<String> {
    let read = Claims(conn).read()?;
    let label = rows(&read)
        .find(|row| row["key"] == key)
        .and_then(|row| row["parent"]["title"].as_str())
        .and_then(|title| title.split_once(':'))
        .map(|(label, _)| label.trim().to_string())
        .filter(|label| !label.is_empty() && !label.contains(' '));
    label
}

/// Your claims, read from the kept notes.
pub struct Claims<'a>(pub &'a Connection);

impl Claims<'_> {
    /// The kept read of your tickets; none before the first.
    pub fn read(&self) -> Option<Value> {
        serde_json::from_str(&keep::serve_get(self.0, READ).ok().flatten()?).ok()
    }

    /// The key whose claim holds `key` (its own, else its story's); none when nobody is on it or `key` is empty.
    pub fn holder(&self, key: &str) -> Option<String> {
        if key.is_empty() {
            return None;
        }
        [Some(key.to_string()), story_of(self.0, key)]
            .into_iter()
            .flatten()
            .find(|claimed| kept(self.0, claimed).is_some())
    }
}

/// The claim that holds `key` (its own, or its story's), as a line saying whose it is; none when nobody is on it or
/// `key` is empty. No time limit.
pub fn held(conn: &Connection, key: &str) -> Option<String> {
    let claimed = Claims(conn).holder(key)?;
    let claim = kept(conn, &claimed)?;
    Some(format!(
        "{claimed} is claimed by {} since {}: PR Watch's session stops here",
        claim["by"].as_str().unwrap_or("a terminal"),
        claim["at"].as_str().unwrap_or("")
    ))
}

#[cfg(test)]
#[path = "tests/claimed.rs"]
mod tests;
