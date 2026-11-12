//! PR Watch's Opus sessions that run alone keep going when a turn ends with work still owed. Opus 5.5 may end a turn
//! with a report while work is owed; with nobody there the session sits idle. Anthropic's answer ("Prompting Claude
//! Opus 5.5", unattended runs) has two parts, both here and shared by the reviews and the tickets:
//! - `STANDING`, their paragraph word for word, ends the first prompt of a review, a plan or a build on Opus
//!   (`stands`, set by `options::Options::end_standing`). Never added to a resumed window: a later change of the prompt
//!   throws its thinking so far away.
//! - `nudge`: one message naming what is open, typed into its window when it has been idle for `IDLE`, at most `LIMIT`
//!   a start, a second only once it worked again.
//!
//! The caller says what is open and whether the session waits on someone (a ticket's question, a review's wait).

use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{claude, clock, keep, log};

use crate::options::Job;
use crate::record::Record;
use crate::{now as turn, tell};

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
        return opus_named(named);
    }
    let own = std::env::var("ANTHROPIC_MODEL")
        .ok()
        .filter(|model| !model.is_empty())
        .or_else(|| {
            let kept = claude::read_settings(&claude::settings_path()?).ok()?;
            kept["model"].as_str().map(String::from)
        })
        .unwrap_or_default();
    own.is_empty() || opus_named(&own)
}

/// Whether the first prompt of `job`, on the model `model`, ends with `STANDING`: a session that runs alone (a full
/// pass, not a short one; a plan or a build) on Opus.
pub fn stands(job: &Job, model: &str) -> bool {
    !job.short && matches!(job.kind, Kind::Review | Kind::Plan | Kind::Build) && opus(model)
}

/// Idle for `IDLE`: its turn ended (a Stop, or the idle notice after it) after the last message, and no run of its
/// latest turn goes on.
pub fn due(session: &Record, last: i64, now: i64) -> bool {
    let ended = matches!(session.event.as_str(), "stop" | "idle")
        && session.event_at > last
        && now - session.event_at >= IDLE;
    ended
        && !prw_usage::units::log_of(&session.claude)
            .is_some_and(|log| turn::runs_in_background(&log.to_string_lossy()))
}

/// The messages sent for one key (a ticket's or a PR's) in one note, to the session's current start.
pub struct Nudges<'a> {
    /// The note that counts them.
    pub note: &'a str,
    pub key: &'a str,
}

impl Nudges<'_> {
    /// What was sent to the start that began at `began`: (count, when the last went).
    pub fn sent(&self, conn: &Connection, began: i64) -> (u32, i64) {
        let kept = keep::note_get(conn, self.note, self.key).ok().flatten();
        let mut parts = kept.as_deref().unwrap_or("").split(':');
        let mut number = || parts.next().and_then(|text| text.parse::<i64>().ok());
        match (number(), number(), number()) {
            (Some(was), Some(count), Some(at)) if was == began => {
                (u32::try_from(count).unwrap_or(LIMIT), at)
            }
            _ => (0, 0),
        }
    }

    /// Whether a message may still come, so a caller that ends idle sessions leaves this one: the last was sent a
    /// moment ago (the session is waking), or fewer than `LIMIT` went and it worked again since the last.
    pub fn holds(&self, conn: &Connection, session: &Record, now: i64) -> bool {
        let (count, last) = self.sent(conn, session.began);
        now - last < IDLE || (count < LIMIT && session.event_at > last)
    }

    /// Tells the session its open `items`, once it is due and fewer than `LIMIT` went this start; keeps the count in
    /// the note and logs it. True when the message went. A failure is logged; the next check tries again.
    pub fn nudge(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        session: &Record,
        items: &str,
        now: i64,
    ) -> bool {
        let (count, last) = self.sent(conn, session.began);
        if count >= LIMIT || !due(session, last, now) {
            return false;
        }
        let key = self.key;
        match tell::send(state_dir, session, &message(items)) {
            Ok(()) => {
                let kept = format!("{}:{}:{now}", session.began, count + 1);
                let _ = keep::note_put(conn, self.note, key, &kept);
                log::action(&format!(
                    "{key}: told its session to go on with its open items ({} of {LIMIT}) at {}",
                    count + 1,
                    clock::stamp(now)
                ));
                true
            }
            Err(why) => {
                log::action(&format!(
                    "{key}: the message to its idle session broke: {why}"
                ));
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(event: &str, event_at: i64) -> Record {
        Record {
            event: event.into(),
            event_at,
            began: 5,
            ..Record::default()
        }
    }

    #[test]
    fn opus_is_named_by_any_model_word_that_holds_it() {
        assert!(opus_named("opus") && opus_named("opusplan") && opus_named("claude-opus-5-5"));
        assert!(!opus_named("sonnet") && !opus("sonnet"));
        assert!(opus("opus"));
    }

    #[test]
    fn due_after_a_stop_or_the_idle_notice_idle_for_two_minutes() {
        assert!(!due(&session("stop", 100), 0, 100 + IDLE - 1));
        assert!(due(&session("stop", 100), 0, 100 + IDLE));
        assert!(due(&session("idle", 100), 0, 100 + IDLE));
        assert!(!due(&session("tool", 100), 0, 100 + IDLE));
        assert!(
            !due(&session("stop", 100), 100, 1000),
            "it did not work since the last message"
        );
    }

    #[test]
    fn a_message_may_still_come_while_the_last_is_fresh_or_the_session_worked_again() {
        use prw_core::store;
        let dir = std::env::temp_dir().join(format!("prw-nudges-{}", std::process::id()));
        let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
        let nudges = Nudges {
            note: "n",
            key: "k",
        };
        let sent = |conn: &mut Connection, count: u32| {
            keep::note_put(conn, "n", "k", &format!("5:{count}:5000")).unwrap();
        };
        let stopped = session("stop", 10);
        assert!(nudges.holds(&conn, &stopped, 1000), "none sent yet");
        sent(&mut conn, 1);
        assert!(nudges.holds(&conn, &stopped, 5000 + IDLE - 1), "just sent");
        assert!(!nudges.holds(&conn, &stopped, 5000 + IDLE), "no work since");
        assert!(
            nudges.holds(&conn, &session("stop", 6000), 9000),
            "worked again"
        );
        sent(&mut conn, LIMIT);
        assert!(
            !nudges.holds(&conn, &session("stop", 6000), 9000),
            "the limit"
        );
        drop(std::fs::remove_dir_all(dir));
    }

    #[test]
    fn the_standing_paragraph_ends_on_the_destructive_actions_line() {
        assert!(STANDING.starts_with("A standing instruction from the user"));
        assert!(STANDING.ends_with("confirmation on risky or destructive actions."));
        assert!(!STANDING.contains("  "));
    }
}
