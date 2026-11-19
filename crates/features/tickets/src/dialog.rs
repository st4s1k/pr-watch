//! Claude Code's own question dialog (its AskUserQuestion tool) open in the window of a ticket's session: the card shows
//! its question with each choice as a button, and a click answers it in the window, the choice picked as a person
//! would: Down to the choice, then Enter. It is read from the session's transcript: a tool call with no result yet. A
//! dialog of several questions takes one click per question, in order (how many were clicked is kept), and the click on
//! the last one presses Enter once more, on Claude Code's review of the answers. A question that takes several choices
//! is answered in the window. A question answered in the window itself is not counted: the card offers it until its
//! result is in the transcript.
use crate::Error;
use std::io::{Read, Seek, SeekFrom};

use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{keep, log};
use serde_json::{json, Value};

use crate::ticket::Ticket;

const TOOL: &str = "AskUserQuestion";
const NOTE: &str = "ticket-dialog";
/// Bytes of a transcript read: an open dialog is at its end.
const TAIL: u64 = 512 * 1024;
const DOWN: &[u8] = b"\x1b[B";
const ENTER: &[u8] = b"\r";

/// An open dialog: its tool call's id and its questions, each {"text", "header", "choices", "multi"}.
pub struct Dialog {
    id: String,
    questions: Vec<Value>,
}

impl Dialog {
    /// The last tool call that asks and has no result yet in the transcript's `text`.
    pub fn open_in(text: &str) -> Option<Self> {
        let mut open: Vec<(String, Value)> = Vec::new();
        for entry in text
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        {
            for part in entry["message"]["content"].as_array().into_iter().flatten() {
                let id = |name: &str| part[name].as_str().unwrap_or("").to_string();
                match part["type"].as_str() {
                    Some("tool_use") if part["name"] == TOOL => {
                        open.push((id("id"), part["input"].clone()))
                    }
                    Some("tool_result") => open.retain(|(asked, _)| *asked != id("tool_use_id")),
                    _ => {}
                }
            }
        }
        let (id, input) = open.pop()?;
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
            json!({"text": one["question"].as_str().unwrap_or(""), "header": one["header"].as_str().unwrap_or(""),
                "choices": choices, "multi": one["multiSelect"] == true})
        })
        .collect();
        (!id.is_empty() && !questions.is_empty()).then_some(Self { id, questions })
    }

    pub(crate) fn read(claude: &str) -> Option<Self> {
        let mut file = std::fs::File::open(prw_usage::units::log_of(claude)?).ok()?;
        let end = file.metadata().ok()?.len();
        file.seek(SeekFrom::Start(end.saturating_sub(TAIL))).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Self::open_in(&String::from_utf8_lossy(&bytes))
    }

    /// How many of the dialog `id` were clicked.
    fn clicked(conn: &Connection, key: &str, id: &str) -> usize {
        let kept = keep::Keep::on(conn).note_get(NOTE, key).ok().flatten();
        kept.as_deref()
            .and_then(|text| text.split_once('\t'))
            .filter(|(kept, _)| *kept == id)
            .and_then(|(_, count)| count.parse().ok())
            .unwrap_or(0)
    }

    /// The dialog open now in the window of the live session on `key`, the question to answer next: {"id", "n", "of",
    /// "text", "header", "choices", "multi"}; none once each question was clicked.
    pub fn of(conn: &Connection, key: &str) -> Option<Value> {
        let ticket = Ticket::of(conn, key);
        let session = ticket.last_session(conn)?;
        ticket
            .sessions(conn)
            .iter()
            .any(|one| one.id == session.id)
            .then_some(())?;
        let found = Self::read(&session.claude)?;
        let at = Self::clicked(conn, key, &found.id);
        let mut next = found.questions.get(at)?.clone();
        next["id"] = json!(found.id);
        next["n"] = json!(at);
        next["of"] = json!(found.questions.len());
        Some(next)
    }

    /// The keys that pick choice `choice` (0 the first), one more Enter when `submits`: the last of several questions.
    fn keys_of(choice: usize, submits: bool) -> Vec<u8> {
        let mut keys = DOWN.repeat(choice);
        keys.extend(ENTER);
        if submits {
            keys.extend(ENTER);
        }
        keys
    }

    /// A click on a choice of the dialog on `key`'s card, asked {"id", "question": its n, "choice": its place}: the keys go
    /// to the session's window while the dialog still asks that question.
    pub fn choose(
        state_dir: &StateDir,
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
        Client::new(state_dir)
            .press(&session.id, &Self::keys_of(choice, of > 1 && at + 1 == of))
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
