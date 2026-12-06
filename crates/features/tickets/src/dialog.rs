use std::path::Path;

use crate::Error;
use prw_core::cli::log::SessionLog;
use prw_core::cli::logentry::LogEntry;
use prw_core::cli::Cli;
use prw_core::sessions::Sessions;
use prw_core::store::Connection;
use prw_core::{keep, log};
use serde_json::{json, Value};

use crate::ticket::Ticket;

const CLAUDE_TOOL: &str = "AskUserQuestion";
const AGY_TOOL: &str = "ask_question";
const NOTE: &str = "ticket-dialog";
const TAIL: u64 = 512 * 1024;
const DOWN: &[u8] = b"\x1b[B";
const ENTER: &[u8] = b"\r";

pub struct Dialog {
    id: String,
    questions: Vec<Value>,
}

impl Dialog {
    fn from_ask(id: &str, input: &Value) -> Option<Self> {
        let questions: Vec<Value> = input["questions"]
            .as_array()?
            .iter()
            .map(|one| {
                let choices: Vec<&str> = one["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|choice| choice["label"].as_str().or_else(|| choice.as_str()))
                    .collect();
                json!({
                    "text": one["question"].as_str().unwrap_or(""),
                    "header": one["header"].as_str().unwrap_or(""),
                    "choices": choices,
                    "multi": one["multiSelect"] == true || one["is_multi_select"] == true,
                })
            })
            .collect();
        (!id.is_empty() && !questions.is_empty()).then_some(Self {
            id: id.to_string(),
            questions,
        })
    }

    fn open_in_entries(entries: Vec<LogEntry>) -> Option<Self> {
        let mut open: Vec<(String, Value)> = Vec::new();
        for entry in entries {
            for call in entry.calls {
                if matches!(call.name.as_str(), CLAUDE_TOOL | AGY_TOOL) {
                    open.push((call.id, call.input));
                }
            }
            for result in entry.results {
                open.retain(|(asked, _)| *asked != result.call_id);
            }
        }
        let (id, input) = open.pop()?;
        Self::from_ask(&id, &input)
    }

    pub fn open_in(text: &str) -> Option<Self> {
        Self::open_in_for(Cli::Claude, text)
    }

    pub fn open_in_for(cli: Cli, text: &str) -> Option<Self> {
        Self::open_in_entries(SessionLog::parse(cli, text))
    }

    pub(crate) fn read_for(
        cli: Cli,
        folder: &Path,
        claude: Option<&prw_core::ConversationId>,
    ) -> Option<Self> {
        let log = claude.and_then(|id| SessionLog::of(cli, folder, id))?;
        Self::open_in_entries(log.tail_entries(TAIL))
    }

    fn from_note(conn: &Connection, session_id: &str) -> Option<Self> {
        let raw = keep::Keep::on(conn)
            .note_get(prw_sessions::event::ASKING, session_id)
            .ok()
            .flatten()?;
        let parsed: Value = serde_json::from_str(&raw).ok()?;
        let id = parsed["id"].as_str()?;
        Self::from_ask(id, &parsed["args"])
    }

    fn clicked(conn: &Connection, key: &str, id: &str) -> usize {
        let kept = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten();
        kept.as_deref()
            .and_then(|text| text.split_once('\t'))
            .filter(|(kept, _)| *kept == id)
            .and_then(|(_, count)| count.parse().ok())
            .unwrap_or(0)
    }

    pub fn of(conn: &Connection, key: &str) -> Option<Value> {
        let ticket = Ticket::of(conn, key);
        let session = ticket.last_session(conn)?;
        ticket
            .sessions(conn)
            .iter()
            .any(|one| one.id == session.id)
            .then_some(())?;
        let found = match session.cli {
            Cli::Agy => Self::from_note(conn, &session.id).or_else(|| {
                Self::read_for(
                    session.cli,
                    Path::new(&session.folder),
                    session.conversation.as_ref(),
                )
            }),
            Cli::Claude => Self::read_for(
                session.cli,
                Path::new(&session.folder),
                session.conversation.as_ref(),
            ),
        }?;
        let at = Self::clicked(conn, key, &found.id);
        let mut next = found.questions.get(at)?.clone();
        next["id"] = json!(found.id);
        next["n"] = json!(at);
        next["of"] = json!(found.questions.len());
        Some(next)
    }

    fn keys_of(choice: usize, submits: bool) -> Vec<u8> {
        let mut keys = DOWN.repeat(choice);
        keys.extend(ENTER);
        if submits {
            keys.extend(ENTER);
        }
        keys
    }

    pub fn choose(
        sessions: &dyn Sessions,
        conn: &mut Connection,
        key: &str,
        asked: &Value,
    ) -> Result<String, Error> {
        let opened = Self::of(conn, key).ok_or_else(|| {
            Error::Refused(format!(
                "PR Watch's session is not asking in {key}'s window"
            ))
        })?;
        if (&opened["id"], &opened["n"]) != (&asked["id"], &asked["question"]) {
            return Err(Error::Refused(
                "Its question in the window changed: look at it again".into(),
            ));
        }
        if opened["multi"] == true {
            return Err(Error::Refused(
                "It takes several choices: answer it in its window".into(),
            ));
        }
        let choices = opened["choices"].as_array().map_or(0, Vec::len);
        let choice = asked["choice"]
            .as_u64()
            .and_then(|place| usize::try_from(place).ok())
            .filter(|place| *place < choices)
            .ok_or_else(|| Error::Refused("No such choice".into()))?;
        let (at, of) = (
            opened["n"].as_u64().unwrap_or(0),
            opened["of"].as_u64().unwrap_or(1),
        );
        let session = Ticket::of(conn, key)
            .last_session(conn)
            .ok_or_else(|| Error::Refused("no session".into()))?;
        let session_id: prw_core::SessionId = session
            .id
            .parse()
            .map_err(|why| Error::Refused(format!("{why}")))?;
        sessions
            .press(&session_id, &Self::keys_of(choice, of > 1 && at + 1 == of))
            .map_err(|why| Error::Refused(format!("Its window did not take the keys: {why}")))?;
        let id = opened["id"].as_str().unwrap_or("");
        keep::Keep::on(conn).note_put(NOTE, key, &format!("{id}\t{}", at + 1))?;
        let label = opened["choices"][choice].as_str().unwrap_or("");
        log::action(&format!(
            "{key}: your choice on My tickets went to PR Watch's session's window: {label}"
        ));
        Ok(format!("{key}: {label}"))
    }
}

#[cfg(test)]
#[path = "tests/dialog.rs"]
mod tests;
