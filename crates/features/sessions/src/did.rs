//! What a review session did: each tool call it made, in the order they ran, one note each in pr-watch.db until the
//! job that owns the session clears them. The rows of a run (prw-reviews) are made of them.
use crate::Error;
use prw_core::keep;
use prw_core::session::Kind;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::event::Event;

const KIND: &str = "session-did";
/// The kinds of session whose tool calls are kept.
const KEPT: [Kind; 1] = [Kind::Review];
/// The tools whose call reads as "<verb> `<what it was given>`": the tool, the verb and the input that names its target.
const VERBS: [(&str, &str, &str); 8] = [
    ("Read", "read", "file_path"),
    ("Grep", "searched for", "pattern"),
    ("Glob", "listed", "pattern"),
    ("Edit", "edited", "file_path"),
    ("MultiEdit", "edited", "file_path"),
    ("Write", "wrote", "file_path"),
    ("WebFetch", "fetched", "url"),
    ("Bash", "ran", "command"),
];
/// How a row says it is PR Watch's own, and why it is there.
pub const BOOK_WHAT: &str = "pr-watch bookkeeping";
pub const BOOK_WHY: &str = "to keep the lock and the status current";

/// One tool call: when, what it did, why (the description it was given), and whether it is PR Watch's own word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub at: i64,
    pub what: String,
    pub why: String,
    pub book: bool,
}

impl Done {
    pub fn keeps(kind: Kind) -> bool {
        KEPT.contains(&kind)
    }

    /// The first two words after `prw` of a command that runs it ("review heartbeat"); none for any other command.
    fn own_words(command: &str) -> Option<String> {
        let mut words = command.split_whitespace();
        let program = words.next()?;
        (program == "prw" || program.ends_with("/prw"))
            .then(|| words.take(2).collect::<Vec<_>>().join(" "))
    }

    /// The row a tool call is: its verb and target, or PR Watch's own word as bookkeeping. None for a call with nothing to say.
    fn row(hook: &Value, at: i64) -> Option<Done> {
        let (tool, input) = (hook["tool_name"].as_str()?, &hook["tool_input"]);
        let why = input["description"]
            .as_str()
            .map(Event::one_line)
            .unwrap_or_default();
        let named = VERBS.iter().find(|(name, ..)| *name == tool);
        let target = named.and_then(|(.., field)| input[*field].as_str());
        if let Some(words) = target.and_then(Self::own_words) {
            return Some(Done {
                at,
                what: format!("{BOOK_WHAT}: {words}"),
                why: BOOK_WHY.into(),
                book: true,
            });
        }
        let what = match (named, target) {
            (Some((_, verb, _)), Some(target)) => format!("{verb} `{}`", Event::one_line(target)),
            _ => tool.to_string(),
        };
        Some(Done {
            at,
            what,
            why,
            book: false,
        })
    }

    /// Keep the tool call `hook` of session `id` made at `at`; a kind of session that is not kept keeps nothing.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn keep(
        conn: &mut Connection,
        id: &str,
        kind: Kind,
        hook: &Value,
        at: i64,
    ) -> Result<(), Error> {
        let Some(done) = Self::keeps(kind).then(|| Self::row(hook, at)).flatten() else {
            return Ok(());
        };
        let micros = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.subsec_micros());
        let key = format!("{id}/{at:012}{micros:06}{:07}", std::process::id());
        let note = json!({"at": done.at, "what": done.what, "why": done.why, "book": done.book});
        keep::Keep::on(conn)
            .note_put(KIND, &key, &note.to_string())
            .map_err(Error::from)
    }

    /// Every tool call kept for session `id`, in the order they ran.
    pub fn of(conn: &Connection, id: &str) -> Result<Vec<Done>, Error> {
        let notes = keep::Keep::on(conn).notes_under(KIND, &format!("{id}/"))?;
        Ok(notes
            .iter()
            .filter_map(|(_, text)| serde_json::from_str::<Value>(text).ok())
            .map(|note| Done {
                at: note["at"].as_i64().unwrap_or_default(),
                what: note["what"].as_str().unwrap_or_default().into(),
                why: note["why"].as_str().unwrap_or_default().into(),
                book: note["book"].as_bool().unwrap_or_default(),
            })
            .collect())
    }

    /// Forget what session `id` did: a new pass starts clean.
    pub fn clear(conn: &mut Connection, id: &str) -> Result<(), Error> {
        keep::Keep::on(conn)
            .note_del_under(KIND, &format!("{id}/"))
            .map_err(Error::from)
    }
}
