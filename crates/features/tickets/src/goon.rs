//! PR Watch's own session on a ticket, on Opus, idle with its steps still open: one message naming them, two at most a
//! start. Opus 5.5 may end a turn while work is owed (Anthropic, "Prompting Claude Opus 5.5", unattended runs); with
//! nobody there the session sits idle. After each check, for each live plan or build session: the ticket's step says
//! what is open. Not the plan written (it waits for Build it, yours), nor the PR's step; not while its question waits
//! for your answer, a prompt holds its window (an approval, Claude Code's question dialog), or a run it started in
//! its latest turn goes on. A second message only once it ran and stopped again after the first. The count is kept
//! per start, so a session started again counts again.
use std::path::Path;

use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::{claude, clock, door, keep, log, settings};
use prw_sessions::record::Record;
use prw_sessions::{now as turn, tell};

use crate::dialog;
use crate::ticket::Ticket;

/// Messages to a session a start; after the second it is left as before.
const LIMIT: u32 = 2;
/// Idle this long: its turn ended, not a pause between two calls.
const IDLE: i64 = 2 * 60;
/// The note of the messages (key: the ticket): `<when the session began>:<count>:<when the last was sent>`.
const NOTE: &str = "ticketgoon";
const PLAN: &str = "reading the ticket, the plan in plan.md, then the step planned";

/// What a step leaves open, as the message says it; none for a step that waits for someone else.
fn open(step: &str) -> Option<&'static str> {
    match step {
        "read" => Some(PLAN),
        "plan" => Some("the plan in plan.md, then the step planned"),
        "build" => Some("the change, a test per criterion, the tests, the PR"),
        "test" => Some("the tests, then the PR"),
        _ => None,
    }
}

fn message(items: &str) -> String {
    format!("Your task still has open items: {items}. Continue with them. If one is blocked, say what is blocking it.")
}

/// Whether a model word is Opus: "opus", "opusplan", "claude-opus-5-5".
fn opus_named(model: &str) -> bool {
    model.to_lowercase().contains("opus")
}

/// Whether the session runs on Opus: the model its kind is set to, else Claude Code's own (its env, then its
/// settings.json; none named: Opus, Claude Code's default).
fn on_opus(state_dir: &Path, session: &Record) -> bool {
    let row = if session.kind == Kind::Build {
        "building"
    } else {
        "planning"
    };
    let (named, _) = settings::model_of(state_dir, row);
    if !named.is_empty() {
        return opus_named(&named);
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

/// What was sent to the start that began at `began`: (count, when the last went).
fn sent(conn: &Connection, key: &str, began: i64) -> (u32, i64) {
    let kept = keep::note_get(conn, NOTE, key).ok().flatten();
    let mut parts = kept.as_deref().unwrap_or("").split(':');
    let mut number = || parts.next().and_then(|text| text.parse::<i64>().ok());
    match (number(), number(), number()) {
        (Some(was), Some(count), Some(at)) if was == began => {
            (u32::try_from(count).unwrap_or(LIMIT), at)
        }
        _ => (0, 0),
    }
}

/// What is open for the session on `key` now, empty when it is owed no message: its step, no question asked, no prompt
/// in its window.
fn items(conn: &Connection, key: &str, session: &Record) -> &'static str {
    let asked = door::read(conn, "question", key)
        .ok()
        .flatten()
        .is_some_and(|kept| kept.state == "asked");
    let Some(items) = Ticket::of(conn, key).step_word().as_deref().and_then(open) else {
        return "";
    };
    if asked || session.event == "approval" || dialog::read(&session.claude).is_some() {
        return "";
    }
    items
}

/// Idle for `IDLE`, its turn ended after the last message (it ran again since), and no run of its latest turn going.
fn due(session: &Record, last: i64, now: i64) -> bool {
    let ended =
        session.event == "stop" && session.event_at > last && now - session.event_at >= IDLE;
    ended
        && !prw_usage::units::log_of(&session.claude)
            .is_some_and(|log| turn::runs_in_background(&log.to_string_lossy()))
}

/// The check's turn: one message to each session due. Failures are logged; the next check tries again.
pub fn run(state_dir: &Path, conn: &mut Connection, now: i64) {
    let mut keys: Vec<String> = prw_sessions::record::live(conn)
        .unwrap_or_default()
        .into_iter()
        .map(|one| one.key)
        .filter(|key| !key.is_empty())
        .collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let Some(session) = Ticket::of(conn, &key).sessions(conn).pop() else {
            continue;
        };
        let (count, last) = sent(conn, &key, session.began);
        let items = items(conn, &key, &session);
        if items.is_empty()
            || count >= LIMIT
            || !on_opus(state_dir, &session)
            || !due(&session, last, now)
        {
            continue;
        }
        match tell::send(state_dir, &session, &message(items)) {
            Ok(()) => {
                let kept = format!("{}:{}:{now}", session.began, count + 1);
                let _ = keep::note_put(conn, NOTE, &key, &kept);
                log::action(&format!(
                    "{key}: told its session to go on with its open items ({} of {LIMIT}) at {}",
                    count + 1,
                    clock::stamp(now)
                ));
            }
            Err(why) => log::action(&format!(
                "{key}: the message to its idle session broke: {why}"
            )),
        }
    }
}
