//! A session's call: it could not settle the PR's check or conflict, and says why. Kept as the note `call` (key: the PR);
//! a note written as plain words (before the session's name was kept) reads as the reason alone.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

const CALL: &str = "call";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Call {
    pub why: String,
    /// The session that made the call; empty when none is known.
    pub session: String,
    /// `clock::stamp` of the call.
    pub at: String,
}

impl Call {
    pub fn put(&self, conn: &mut Connection, pr: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).unwrap_or_default();
        keep::Keep::on(conn).note_put(CALL, pr, &text)
    }

    pub fn of(conn: &Connection, pr: &str) -> Result<Option<Call>, Failure> {
        Ok(keep::Keep::on(conn).note_get(CALL, pr)?.map(|text| {
            serde_json::from_str(&text).unwrap_or(Call {
                why: text,
                ..Call::default()
            })
        }))
    }
}
