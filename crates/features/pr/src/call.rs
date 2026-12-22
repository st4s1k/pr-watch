use prw_core::session::Kind;
use prw_store::checkouts;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use serde::{Deserialize, Serialize};

use crate::jobs::Job;
use crate::outcome::Outcome;

const CALL: &str = "call";

pub const READ_FOUND: &str = "; the read found: ";
pub const REREAD_WHY: &str = "read again at its limit: ";
pub const NEVER_WHOLE: &str = "GitHub's answer on this PR is never whole: ";
pub const ENDED_FIXES: &str = "fix sessions ended with work waiting";
pub const WAITS_FOR_CALL: &str = "the open work waits for your call";

pub fn reason(why: &str) -> &str {
    why.split(READ_FOUND).next().unwrap_or(why).trim()
}

pub fn found_at_limit(why: &str) -> Option<&str> {
    why.strip_prefix(REREAD_WHY)
}

pub fn for_a_cut_read(why: &str) -> bool {
    why.starts_with(NEVER_WHOLE)
}

pub fn for_open_work(why: &str) -> bool {
    let unsaved = why.contains("unsaved file") || why.contains(checkouts::UNSAVED);
    let no_fix = format!("no {} session lives", Kind::Fix.word());
    let reread = found_at_limit(why).is_some_and(|found| found.starts_with(&no_fix));
    let own_end = why.split_once(' ').is_some_and(|(job, said)| {
        Job::of_id(job) == Some(Job::Fix)
            && said.strip_prefix("done: ") == Some(Outcome::FixYourCall.word())
    });
    !unsaved
        && (reread
            || own_end
            || why.starts_with(checkouts::FIX_STOPPED)
            || why.contains(ENDED_FIXES)
            || why.starts_with(WAITS_FOR_CALL))
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Call {
    pub why: String,
    pub session: String,
    pub at: String,
}

impl Call {
    pub fn put(&self, conn: &mut Db, pr: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).unwrap_or_default();
        keep::Keep::on(conn).note_put(CALL, pr, &text)
    }

    pub fn of(conn: &Db, pr: &str) -> Result<Option<Call>, Failure> {
        Ok(keep::Keep::on(conn).note_get(CALL, pr)?.map(|text| {
            serde_json::from_str(&text).unwrap_or(Call {
                why: text,
                ..Call::default()
            })
        }))
    }
}

#[cfg(test)]
#[path = "tests/call.rs"]
mod tests;
