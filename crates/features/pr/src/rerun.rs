//! What PR Watch or you did about a failing check: ran it again, when, at which head, and how it went. One note per PR
//! and check (key: `<PR> <check>`); the latest overwrites. The head's once-only guard is `engine::RERUN`, not this.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

const RERUNS: &str = "rerun-of";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Rerun {
    /// `clock::stamp` of the run.
    pub at: String,
    /// `app` (PR Watch's own) or `you` (the Re-run press).
    pub by: String,
    pub head: String,
    /// Whether GitHub took the rerun; `why` holds its refusal otherwise.
    pub ok: bool,
    pub why: String,
}

impl Rerun {
    pub fn put(&self, conn: &mut Connection, pr: &str, check: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).unwrap_or_default();
        keep::Keep::on(conn).note_put(RERUNS, &format!("{pr} {check}"), &text)
    }

    /// The reruns of `pr`, by check name.
    pub fn of(conn: &Connection, pr: &str) -> Result<Vec<(String, Rerun)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes_under(RERUNS, &format!("{pr} "))?
            .into_iter()
            .filter_map(|(key, text)| {
                let check = key.strip_prefix(&format!("{pr} "))?.to_string();
                Some((check, serde_json::from_str(&text).ok()?))
            })
            .collect())
    }
}
