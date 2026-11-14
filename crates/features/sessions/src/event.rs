//! What a session's hooks tell: `prw event <session> stop|approval|idle|end|tool`, the hook's JSON on stdin. The
//! session's latest event and its state are kept in pr-watch.db; prw serve sees the db change and takes it at once.
//! Nothing here guesses from the session's screen.

use crate::Error;
use prw_core::statedir::StateDir;
use prw_core::{clock, store};
use serde_json::Value;

use crate::images::Images;
use crate::record::{self, Change, Record};
use crate::{did, end, launch, story, worked, Session};

/// The longest a live line is: what the session says it does, or its tool call's description.
const LINE: usize = 160;

/// `text` on one line: its whitespace folded, cut at `limit` characters.
pub fn cut(text: &str, limit: usize) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match folded.char_indices().nth(limit) {
        Some((cut, _)) => format!("{}…", folded[..cut].trim_end()),
        None => folded,
    }
}

/// One line of `text`, cut at `LINE` characters.
pub fn one_line(text: &str) -> String {
    cut(text, LINE)
}

/// What a tool call says, the way the card shows it: the description Claude wrote, else the table's few words
/// (doing.rs), else nothing: never the command or the path.
fn tool_line(hook: &Value) -> String {
    let (tool, input) = (
        hook["tool_name"].as_str().unwrap_or_default(),
        &hook["tool_input"],
    );
    let described = input["description"].as_str().unwrap_or_default();
    if described.is_empty() {
        one_line(&crate::doing::words_of(tool, input))
    } else {
        one_line(described)
    }
}

/// Applies one event of the session `id`; `input` is the hook's JSON (empty or not JSON: no more than the word).
pub fn apply(state_dir: &StateDir, id: &str, word: &str, input: &str) -> Result<String, Error> {
    if ![
        "stop", "approval", "idle", "end", "tool", "status", "prompt",
    ]
    .contains(&word)
    {
        return Err(Error::NotAnEvent(word.into()));
    }
    let hook: Value = serde_json::from_str(input).unwrap_or_default();
    let mut conn = store::open(&state_dir.db())?;
    let session = record::get(&conn, id)?.ok_or_else(|| Error::NoSession(id.into()))?;
    // the status line and the prompt hook only print the ticket's PRs' state: the session's record stays as it is
    match word {
        "status" => {
            let shown = story::lines(state_dir, &session.key);
            return Ok(if shown.is_empty() {
                shown
            } else {
                shown + "\n"
            });
        }
        "prompt" => return Ok(story::block(state_dir, &session)),
        _ => {}
    }
    // a late word of a session that is closed changes nothing
    if session.state == "ended" {
        return Ok(format!("{id} has ended\n"));
    }
    // a turn that ends with a run going and no line is sent back (exit 2, the words on stderr)
    if word == "stop" && !crate::now::owed(&session, &hook).is_empty() {
        return Err(Error::SayFirst);
    }
    // a chat's turn that ends with your message unanswered is sent back the same way
    if word == "stop" && crate::unanswered::Unanswered::new(&conn, &session, &hook).owed() {
        return Err(Error::SayInChat(session.key.clone()));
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
            state: Some(Session::WaitsForApproval),
            ..base()
        },
        "idle" => Change {
            state: Some(Session::Idle),
            ..base()
        },
        "tool" => Change {
            state: Some(Session::Working),
            tool: Some(&line),
            ..base()
        },
        "stop" => Change {
            state: Some(Session::Idle),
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
        did::keep(&mut conn, (id, session.kind), &hook, at)?;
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
    state_dir: &StateDir,
    session: &Record,
    at: i64,
) -> Result<(), Error> {
    let gone = Change {
        event: "end",
        ..Change::default()
    };
    if record::done_since(conn, session)? || session.restarted {
        worked::log(conn, state_dir, session, None);
        Images::of(state_dir).prune();
        let over = Change {
            state: Some(Session::Ended),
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
        .inspect_err(|_| drop(record::set_state(conn, &session.id, Session::Ended)))
}
