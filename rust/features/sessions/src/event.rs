//! What a session's hooks tell: `prw event <session> stop|approval|idle|end|tool`, the hook's JSON on stdin. The
//! session's latest event and its state are kept in pr-watch.db; prw serve sees the db change and takes it at once.
//! Nothing here guesses from the session's screen.
use std::path::Path;

use prw_core::{clock, paths, store};
use serde_json::Value;

use crate::record::{self, Change, Record};
use crate::{did, end, launch};

/// The longest a live line is: what the session says it does, or its tool call's description.
const LINE: usize = 160;

/// One line of `text`: its whitespace folded, cut at `LINE` characters.
pub fn one_line(text: &str) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match folded.char_indices().nth(LINE) {
        Some((cut, _)) => format!("{}…", folded[..cut].trim_end()),
        None => folded,
    }
}

/// The description of a tool call, the way the card shows it: the one Claude wrote, else the command, the file or the
/// tool's name.
fn tool_line(hook: &Value) -> String {
    let input = &hook["tool_input"];
    ["description", "command", "file_path", "pattern"]
        .iter()
        .find_map(|name| input[*name].as_str().filter(|text| !text.is_empty()))
        .or_else(|| hook["tool_name"].as_str())
        .map(one_line)
        .unwrap_or_default()
}

/// Applies one event of the session `id`; `input` is the hook's JSON (empty or not JSON: no more than the word).
pub fn apply(state_dir: &Path, id: &str, word: &str, input: &str) -> Result<String, String> {
    if !["stop", "approval", "idle", "end", "tool"].contains(&word) {
        return Err(format!(
            "{word} is not an event: stop, approval, idle, end, tool"
        ));
    }
    let hook: Value = serde_json::from_str(input).unwrap_or_default();
    let mut conn = store::open(&paths::db(state_dir))?;
    let session = record::get(&conn, id)?.ok_or_else(|| format!("no session {id} is kept"))?;
    // a late word of a session that is closed changes nothing
    if session.state == "ended" {
        return Ok(format!("{id} has ended\n"));
    }
    // a turn that ends with a run going and no line is sent back (exit 2, the words on stderr)
    if word == "stop" && !crate::now::owed(&session, &hook).is_empty() {
        return Err(crate::now::SAY.into());
    }
    let at = clock::now();
    let base = || Change {
        event: word,
        ..Change::default()
    };
    let (said, line) = (
        hook["last_assistant_message"].as_str().map(one_line),
        tool_line(&hook),
    );
    let change = match word {
        "approval" => Change {
            state: Some("waits_for_approval"),
            ..base()
        },
        "idle" => Change {
            state: Some("idle"),
            ..base()
        },
        "tool" => Change {
            state: Some("working"),
            tool: Some(&line),
            ..base()
        },
        "stop" => Change {
            state: Some("idle"),
            now: said.as_deref(),
            restarted: Some(false),
            ..base()
        },
        _ => {
            ended(&mut conn, state_dir, &session, at)?;
            return Ok(format!("{id}: end\n"));
        }
    };
    record::change(&mut conn, id, &change, at)?;
    if word == "tool" {
        did::keep(&mut conn, (id, &session.kind), &hook, at)?;
    }
    if word == "stop" && record::done_since(&conn, &session)? {
        end::close(&mut conn, state_dir, &session)?;
    }
    Ok(format!("{id}: {word}\n"))
}

/// The program of the session ended: with its owner's done the session is over; without one it is started again once,
/// then it is Stopped (ended) for the maintainer.
fn ended(
    conn: &mut store::Connection,
    state_dir: &Path,
    session: &Record,
    at: i64,
) -> Result<(), String> {
    let gone = Change {
        event: "end",
        ..Change::default()
    };
    if record::done_since(conn, session)? || session.restarted {
        let over = Change {
            state: Some("ended"),
            ..gone
        };
        return record::change(conn, &session.id, &over, at);
    }
    let again = Change {
        restarted: Some(true),
        ..gone
    };
    record::change(conn, &session.id, &again, at)?;
    launch::resume(state_dir, &session.id)
        .inspect_err(|_| drop(record::set_state(conn, &session.id, "ended")))
}
