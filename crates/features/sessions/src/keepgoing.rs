//! PR Watch's sessions that run alone keep going when a turn ends with work still owed. Opus 5.5 may end a turn with a
//! report while work is owed; with nobody there the session sits idle. Anthropic's answer ("Prompting Claude Opus 5.5",
//! unattended runs) has two parts:
//! - `STANDING`, their paragraph word for word, ends the first prompt of a review, a plan or a build on Opus
//!   (`stands`, set by `options::Options::end_standing`). Never added to a resumed window: a later change of the prompt
//!   throws its thinking so far away.
//! - The message that names what is open (`message`, `ticket_items`), `IDLE` after the turn ended and at most `LIMIT`
//!   a start. The session watch alone sends it, to a session of any kind on any model (`pulse`, sign `idle-open`).

use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::{claude, keep};

use crate::options::Job;

/// Messages to a session a start; after the second it is left as before.
pub const LIMIT: u32 = 2;
/// Idle this long: its turn ended, not a pause between two calls.
pub const IDLE: i64 = 2 * 60;

/// Anthropic's paragraph for a session that runs alone, word for word.
pub const STANDING: &str = "A standing instruction from the user, the person you are working for. It is about how your turns end. A message \
with no tool call in it ends your turn, and the work stops there until you are asked to continue. The user has \
seen you end turns in four ways while work they asked for was still owed, and does not want any of them. One: a \
long summary of what was done that closes by announcing the next step and has no tool call, so the next thing \
never starts. Two: an offer to carry on with something unless the user would prefer otherwise, which stops to \
wait for an answer the user was not going to give. Three: a list of decisions for the user when, by your own \
account, none of them blocks the rest of the work. Four: deciding that this is a good place to report, because \
the turn has been long or a milestone is done. Status notes are welcome, and so are your recommendations on open \
decisions, but put them in the same message as your next tool call and carry on with whatever does not depend on \
the user's answer. If you notice yourself inviting the user to redirect you or offering to wait, delete it and do \
the next thing. The stops the user does want are the ones where nothing can move without them, or where the \
thing blocking you is deliberately protected from you. This does not override the need for confirmation on \
risky or destructive actions.";

/// The messages sent for one key (a ticket's or a PR's) in one note, to the session's current start.
pub struct Nudges<'a> {
    /// The note that counts them.
    pub note: &'a str,
    pub key: &'a str,
}

impl Nudges<'_> {
    /// What was sent to the start that began at `began`: (count, when the last went).
    pub fn sent(&self, conn: &Connection, began: i64) -> (u32, i64) {
        let kept = keep::Keep::on(conn)
            .note_get(self.note, self.key)
            .ok()
            .flatten();
        let mut parts = kept.as_deref().unwrap_or("").split(':');
        let mut number = || parts.next().and_then(|text| text.parse::<i64>().ok());
        match (number(), number(), number()) {
            (Some(was), Some(count), Some(at)) if was == began => {
                (u32::try_from(count).unwrap_or(LIMIT), at)
            }
            _ => (0, 0),
        }
    }

    /// What a ticket's step leaves open, as the message says it; none for a step that waits for someone else (a plan
    /// written waits for Build it, the PR's step is the PR's).
    pub fn ticket_items(step: &str) -> Option<&'static str> {
        match step {
            "read" => Some("reading the ticket, the plan in plan.md, then the step planned"),
            "plan" => Some("the plan in plan.md, then the step planned"),
            "build" => Some("the change, a test per criterion, the tests, the PR"),
            "test" => Some("the tests, then the PR"),
            _ => None,
        }
    }

    /// What the message says: the items still open.
    pub fn message(items: &str) -> String {
        format!("Your task still has open items: {items}. Continue with them. If one is blocked, say what is blocking it.")
    }

    /// Whether a model word is Opus: "opus", "opusplan", "claude-opus-5-5".
    pub fn opus_named(model: &str) -> bool {
        model.to_lowercase().contains("opus")
    }

    /// Whether a session whose kind is set to the model `named` runs on Opus: the one named, else Claude Code's own (its
    /// env, then its settings.json; none named: Opus, Claude Code's default).
    pub fn opus(named: &str) -> bool {
        if !named.is_empty() {
            return Nudges::opus_named(named);
        }
        let own = std::env::var("ANTHROPIC_MODEL")
            .ok()
            .filter(|model| !model.is_empty())
            .or_else(|| {
                let kept = claude::read_settings(&claude::settings_path()?).ok()?;
                kept["model"].as_str().map(String::from)
            })
            .unwrap_or_default();
        own.is_empty() || Nudges::opus_named(&own)
    }

    /// Whether the first prompt of `job`, on the model `model`, ends with `STANDING`: a session that runs alone (a full
    /// pass, not a short one; a plan or a build) on Opus.
    pub fn stands(job: &Job, model: &str) -> bool {
        !job.short
            && matches!(job.kind, Kind::Review | Kind::Plan | Kind::Build)
            && Nudges::opus(model)
    }
}

#[cfg(test)]
#[path = "tests/keepgoing.rs"]
mod tests;
