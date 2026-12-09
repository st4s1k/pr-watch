use crate::Error;
use prw_core::session::Kind;
use prw_store::keep;
use prw_store::store::Connection;
use serde_json::{json, Value};

use crate::event::Event;

const KIND: &str = "session-did";
const KEPT: [Kind; 1] = [Kind::Review];
const VERBS: [(&str, &str, &str); 20] = [
    ("Read", "read", "file_path"),
    ("Grep", "searched for", "pattern"),
    ("Glob", "listed", "pattern"),
    ("Edit", "edited", "file_path"),
    ("MultiEdit", "edited", "file_path"),
    ("Write", "wrote", "file_path"),
    ("WebFetch", "fetched", "url"),
    ("Bash", "ran", "command"),
    ("read_file", "read", "Path"),
    ("view_file", "read", "AbsolutePath"),
    ("grep_search", "searched for", "Query"),
    ("find_by_name", "listed", "Pattern"),
    ("edit_file", "edited", "Path"),
    ("write_file", "wrote", "Path"),
    ("replace_file_content", "edited", "TargetFile"),
    ("multi_replace_file_content", "edited", "TargetFile"),
    ("write_to_file", "wrote", "TargetFile"),
    ("sed_file", "edited", "File"),
    ("search_web", "searched for", "query"),
    ("run_command", "ran", "CommandLine"),
];
pub const BOOK_WHAT: &str = "pr-watch bookkeeping";
pub const BOOK_WHY: &str = "to keep the lock and the status current";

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

    fn own_words(command: &str) -> Option<String> {
        let mut words = command.split_whitespace();
        let program = words.next()?;
        let base = program.rsplit('/').next().unwrap_or(program);
        (prw_core::session::Tool::parse(base).is_some() || base == "prw")
            .then(|| words.take(2).collect::<Vec<_>>().join(" "))
    }

    fn row(hook: &Value, at: i64) -> Option<Done> {
        let (tool, input) = hook["tool_name"]
            .as_str()
            .map(|name| (name, &hook["tool_input"]))
            .or_else(|| {
                hook["toolCall"]["name"]
                    .as_str()
                    .map(|name| (name, &hook["toolCall"]["args"]))
            })?;
        let why = input["description"]
            .as_str()
            .or_else(|| input["toolSummary"].as_str())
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
        let micros = prw_types::clock::subsec_micros();
        let key = format!("{id}/{at:012}{micros:06}{:07}", std::process::id());
        let note = json!({"at": done.at, "what": done.what, "why": done.why, "book": done.book});
        keep::Keep::on(conn)
            .note_put(KIND, &key, &note.to_string())
            .map_err(Error::from)
    }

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

    pub fn clear(conn: &mut Connection, id: &str) -> Result<(), Error> {
        keep::Keep::on(conn)
            .note_del_under(KIND, &format!("{id}/"))
            .map_err(Error::from)
    }
}
