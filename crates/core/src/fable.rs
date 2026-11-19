//! The Fable limit: Claude Code's "You've reached your Fable limit" stops Fable and nothing else. The app keeps its
//! reset as a mark; a start set to Fable then runs on Opus at the next effort up (Fable high becomes Opus xhigh)
//! until the reset, and every other start goes on.
use crate::keep;
use crate::store::Connection;
use crate::wire::Failure;

const NOTE: &str = "fable-until";
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The Fable limit, read from and kept in the state.
pub struct Fable;

impl Fable {
    /// The reset Fable waits for, while it is ahead.
    pub fn limited_until(conn: &Connection, now: i64) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(NOTE, "all")
            .ok()
            .flatten()
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|until| *until > now)
    }

    /// Fable is limited until `until`.
    pub fn mark(conn: &mut Connection, until: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(NOTE, "all", &until.to_string())
    }

    /// The effort a start runs with on Opus, when it is a Fable start while Fable is limited (one effort up);
    /// None when the start goes on as it is.
    pub fn fall_back(conn: &Connection, now: i64, model: &str, effort: &str) -> Option<String> {
        if !is_fable(model) || Self::limited_until(conn, now).is_none() {
            return None;
        }
        let up = EFFORTS.iter().position(|known| *known == effort);
        Some(up.map_or(effort.to_string(), |at| {
            EFFORTS[(at + 1).min(EFFORTS.len() - 1)].to_string()
        }))
    }
}

/// Whether a words of the model ("fable", "claude-fable-5-2") names Fable.
pub fn is_fable(model: &str) -> bool {
    model.to_lowercase().contains("fable")
}

#[cfg(test)]
#[path = "tests/fable.rs"]
mod tests;
