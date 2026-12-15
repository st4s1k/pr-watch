use crate::Error;
use prw_core::session::Kind;
use prw_store::keep;
use prw_store::store::Db;
use serde_json::{json, Value};

use crate::event::Event;

const KIND: &str = "session-did";
const TURN: &str = "session-turn";
const KEPT: [Kind; 2] = [Kind::Review, Kind::Chat];
const VERBS: [(&str, &str, &str, DoneKind); 20] = [
    ("Read", "read", "file_path", DoneKind::Read),
    ("Grep", "searched for", "pattern", DoneKind::Other),
    ("Glob", "listed", "pattern", DoneKind::Other),
    ("Edit", "edited", "file_path", DoneKind::Edit),
    ("MultiEdit", "edited", "file_path", DoneKind::Edit),
    ("Write", "wrote", "file_path", DoneKind::Edit),
    ("WebFetch", "fetched", "url", DoneKind::Other),
    ("Bash", "ran", "command", DoneKind::Command),
    ("read_file", "read", "Path", DoneKind::Read),
    ("view_file", "read", "AbsolutePath", DoneKind::Read),
    ("grep_search", "searched for", "Query", DoneKind::Other),
    ("find_by_name", "listed", "Pattern", DoneKind::Other),
    ("edit_file", "edited", "Path", DoneKind::Edit),
    ("write_file", "wrote", "Path", DoneKind::Edit),
    (
        "replace_file_content",
        "edited",
        "TargetFile",
        DoneKind::Edit,
    ),
    (
        "multi_replace_file_content",
        "edited",
        "TargetFile",
        DoneKind::Edit,
    ),
    ("write_to_file", "wrote", "TargetFile", DoneKind::Edit),
    ("sed_file", "edited", "File", DoneKind::Edit),
    ("search_web", "searched for", "query", DoneKind::Other),
    ("run_command", "ran", "CommandLine", DoneKind::Command),
];
pub const BOOK_WHAT: &str = "pr-watch bookkeeping";
pub const BOOK_WHY: &str = "to keep the lock and the status current";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoneKind {
    Command,
    Read,
    Edit,
    Book,
    Other,
}

impl DoneKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Read => "read",
            Self::Edit => "edit",
            Self::Book => "book",
            Self::Other => "other",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw {
            "command" => Self::Command,
            "read" => Self::Read,
            "edit" => Self::Edit,
            "book" => Self::Book,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub at: i64,
    pub what: String,
    pub why: String,
    pub book: bool,
    pub kind: DoneKind,
    pub target: String,
    pub failed: bool,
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

    fn response_failed(value: &Value) -> bool {
        value["is_error"] == true
            || value["isError"] == true
            || value["interrupted"] == true
            || value["exit_code"].as_i64().is_some_and(|code| code != 0)
            || value["exitCode"].as_i64().is_some_and(|code| code != 0)
            || value["status"]
                .as_str()
                .is_some_and(|status| status.eq_ignore_ascii_case("error"))
            || value["error"]
                .as_str()
                .is_some_and(|error| !error.trim().is_empty())
            || value["error"].is_object()
    }

    fn is_failed(hook: &Value) -> bool {
        Self::response_failed(hook)
            || Self::response_failed(&hook["tool_response"])
            || Self::response_failed(&hook["toolResponse"])
            || Self::response_failed(&hook["toolResult"])
            || Self::response_failed(&hook["result"])
            || Self::response_failed(&hook["toolCall"])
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
        let target = named.and_then(|(_, _, field, _)| input[*field].as_str());
        let failed = Self::is_failed(hook);
        if let Some(words) = target.and_then(Self::own_words) {
            return Some(Done {
                at,
                what: format!("{BOOK_WHAT}: {words}"),
                why: BOOK_WHY.into(),
                book: true,
                kind: DoneKind::Book,
                target: target.unwrap_or_default().into(),
                failed,
            });
        }
        let (what, kind) = match (named, target) {
            (Some((_, verb, _, kind)), Some(target)) => {
                (format!("{verb} `{}`", Event::one_line(target)), *kind)
            }
            (Some((_, _, _, kind)), None) => (tool.to_string(), *kind),
            _ => (tool.to_string(), DoneKind::Other),
        };
        let target_text = target
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        Some(Done {
            at,
            what,
            why,
            book: false,
            kind,
            target: target_text,
            failed,
        })
    }

    pub fn keep(conn: &mut Db, id: &str, kind: Kind, hook: &Value, at: i64) -> Result<(), Error> {
        let Some(done) = Self::keeps(kind).then(|| Self::row(hook, at)).flatten() else {
            return Ok(());
        };
        let micros = prw_types::clock::subsec_micros();
        let key = format!("{id}/{at:012}{micros:06}{:07}", std::process::id());
        let note = json!({
            "at": done.at,
            "what": done.what,
            "why": done.why,
            "book": done.book,
            "kind": done.kind.as_str(),
            "target": done.target,
            "failed": done.failed,
        });
        keep::Keep::on(conn)
            .note_put(KIND, &key, &note.to_string())
            .map_err(Error::from)
    }

    pub fn start_turn(conn: &mut Db, id: &str, at: i64) -> Result<(), Error> {
        let note = json!({"began": at});
        keep::Keep::on(conn)
            .note_put(TURN, id, &note.to_string())
            .map_err(Error::from)
    }

    pub fn turn_began(conn: &Db, id: &str) -> Option<i64> {
        let raw = keep::Keep::on(conn).note_get(TURN, id).ok().flatten()?;
        serde_json::from_str::<Value>(&raw)
            .ok()?
            .get("began")?
            .as_i64()
            .filter(|at| *at > 0)
    }

    pub fn of(conn: &Db, id: &str) -> Result<Vec<Done>, Error> {
        let notes = keep::Keep::on(conn).notes_under(KIND, &format!("{id}/"))?;
        Ok(notes
            .iter()
            .filter_map(|(_, text)| serde_json::from_str::<Value>(text).ok())
            .map(|note| Done {
                at: note["at"].as_i64().unwrap_or_default(),
                what: note["what"].as_str().unwrap_or_default().into(),
                why: note["why"].as_str().unwrap_or_default().into(),
                book: note["book"].as_bool().unwrap_or_default(),
                kind: DoneKind::parse(note["kind"].as_str().unwrap_or_default()),
                target: note["target"].as_str().unwrap_or_default().into(),
                failed: note["failed"].as_bool().unwrap_or_default(),
            })
            .collect())
    }

    pub fn clear(conn: &mut Db, id: &str) -> Result<(), Error> {
        keep::Keep::on(conn).note_del_under(KIND, &format!("{id}/"))?;
        keep::Keep::on(conn).note_del(TURN, id)?;
        Ok(())
    }
}
