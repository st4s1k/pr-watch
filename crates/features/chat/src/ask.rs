//! A chat's asks to the sessions of its card: `prw sessions <chat> tell`. One open ask per session per chat. A session
//! at work gets it when its turn ends, an idle one now, one held by a prompt in its window nothing. The told session
//! asks back with `prw chat <id> ask` (your next answer goes to it) and gives the result with `say`, which closes the
//! ask; both only while its ask is open. Every send is one marked line.

use prw_core::chat::Chat;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_sessions::record::{self, Change, Record};
use prw_sessions::Session;
use rusqlite::{params, OptionalExtension};
use serde_json::json;

use crate::time;

pub struct Ask {
    pub session: String,
    pub n: i64,
    pub at: i64,
    pub text: String,
    pub state: String,
}

fn broken(why: rusqlite::Error) -> String {
    format!("pr-watch.db: {why}")
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The ask this session holds open from this chat: queued, sent, late or asked back.
pub fn open_ask(conn: &Connection, chat: &str, session: &str) -> Option<Ask> {
    conn.query_row(
        "SELECT session, n, at, text, state FROM chat_asks WHERE chat = ?1 AND session = ?2 AND state != 'replied'
         ORDER BY n DESC LIMIT 1",
        params![chat, session],
        |row| {
            Ok(Ask {
                session: row.get(0)?,
                n: row.get(1)?,
                at: row.get(2)?,
                text: row.get(3)?,
                state: row.get(4)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

fn put(conn: &mut Connection, chat: &str, ask: &Ask) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "INSERT OR REPLACE INTO chat_asks (chat, session, n, at, text, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![chat, ask.session, ask.n, ask.at, ask.text, ask.state],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

/// The asks of the chat close (its session ended).
pub fn close_all(conn: &mut Connection, chat: &str) -> Result<(), String> {
    let tx = store::write(conn).map_err(broken)?;
    tx.execute(
        "UPDATE chat_asks SET state = 'replied' WHERE chat = ?1",
        [chat],
    )
    .map_err(broken)?;
    tx.commit().map_err(broken)
}

impl Ask {
    /// The newest ask of this chat whose session asked back and waits for your answer.
    pub fn waiting(conn: &Connection, chat: &str) -> Option<Ask> {
        let session: String = conn
            .query_row(
                "SELECT session FROM chat_asks WHERE chat = ?1 AND state = 'asked' ORDER BY at DESC, n DESC LIMIT 1",
                [chat],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()?;
        open_ask(conn, chat, &session)
    }

    /// The result of the told session: this ask closes. False when it could not be kept.
    pub fn replied(mut self, conn: &mut Connection, chat: &str) -> bool {
        self.state = "replied".into();
        put(conn, chat, &self).is_ok()
    }

    /// The told session asks back: this ask stays open and waits for your answer. False when it could not be kept.
    pub fn asked_back(mut self, conn: &mut Connection, chat: &str, now: i64) -> bool {
        self.state = "asked".into();
        self.at = now;
        put(conn, chat, &self).is_ok()
    }

    /// Your answer goes to this ask's session, word for word. `None` when that session ended: the ask closes.
    pub fn answer(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        chat: &Chat,
        text: &str,
        now: i64,
    ) -> Option<Result<String, String>> {
        let Some(record) = record::get(conn, &self.session)
            .ok()
            .flatten()
            .filter(|one| one.state != "ended")
        else {
            let _ = close_one(conn, &chat.id, self);
            return None;
        };
        Some(tell(state_dir, conn, chat, &record, text, now))
    }
}

fn mark(chat: &str, ask: &Ask) -> String {
    format!(
        "[chat {chat} · ask {}] {} (reply with: prw chat {chat} ask \"<question>\" for a question, or prw chat {chat} say \"<result>\" for the result, while this ask is open)",
        ask.n,
        one_line(&ask.text)
    )
}

fn status(conn: &mut Connection, chat: &str, text: &str, now: i64) {
    let _ = Chat::add(conn, chat, "app", "status", text, &json!({}), now);
}

/// What became of a try to hand an ask over.
pub enum Delivery {
    Sent,
    Queued,
    Prompt,
}

fn deliver(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &str,
    ask: &mut Ask,
    session: &Record,
    now: i64,
) -> Result<Delivery, String> {
    match session.state.as_str() {
        "waits_for_approval" => return Ok(Delivery::Prompt),
        "idle" => {}
        _ => return Ok(Delivery::Queued),
    }
    // taken before the send, so a second sender (the check, while this one runs) finds it taken
    let (was, was_at) = (ask.state.clone(), ask.at);
    ask.state = "sent".into();
    ask.at = now;
    put(conn, chat, ask)?;
    if let Err(why) = Client::new(state_dir).send(&session.host, &mark(chat, ask)) {
        ask.state = was;
        ask.at = was_at;
        put(conn, chat, ask)?;
        return Err(why);
    }
    let change = Change {
        state: Some(Session::Working),
        event: "prompt",
        ..Change::default()
    };
    record::change(conn, &session.id, &change, now)?;
    Ok(Delivery::Sent)
}

/// `prw sessions <chat> tell <who> "<text>"`: the answer at once; the send when the session can hear it.
pub fn tell(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    session: &Record,
    text: &str,
    now: i64,
) -> Result<String, String> {
    let name = &session.id;
    let mut ask = match open_ask(conn, &chat.id, name) {
        // before it went, a second tell joins the first; after, it is the same ask with the new words
        Some(open) if open.state == "queued" => Ask {
            text: format!("{} {}", open.text, text),
            ..open
        },
        Some(open) => Ask {
            text: text.to_string(),
            state: "queued".into(),
            ..open
        },
        None => {
            let n: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(n), 0) + 1 FROM chat_asks WHERE chat = ?1",
                    [&chat.id],
                    |row| row.get(0),
                )
                .map_err(broken)?;
            Ask {
                session: name.clone(),
                n,
                at: now,
                text: text.to_string(),
                state: "queued".into(),
            }
        }
    };
    put(conn, &chat.id, &ask)?;
    match deliver(state_dir, conn, &chat.id, &mut ask, session, now)? {
        Delivery::Sent | Delivery::Queued => {}
        Delivery::Prompt => {
            status(
                conn,
                &chat.id,
                &format!("{name} waits for your approval in its window"),
                now,
            );
            return Ok(format!(
                "{name} waits for your approval in its window; nothing was sent"
            ));
        }
    }
    Ok(format!("Queued for {name}"))
}

/// After a check: what waited for a session's turn goes now, once.
pub fn deliver_queued(state_dir: &StateDir, conn: &mut Connection, now: i64) {
    let Ok(mut query) = conn
        .prepare("SELECT chat, session, n, at, text, state FROM chat_asks WHERE state = 'queued'")
    else {
        return;
    };
    let queued: Vec<(String, Ask)> = query
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                Ask {
                    session: row.get(1)?,
                    n: row.get(2)?,
                    at: row.get(3)?,
                    text: row.get(4)?,
                    state: row.get(5)?,
                },
            ))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default();
    drop(query);
    for (chat, mut ask) in queued {
        let Some(session) = record::get(conn, &ask.session)
            .ok()
            .flatten()
            .filter(|one| one.state != "ended")
        else {
            let _ = close_one(conn, &chat, &ask);
            continue;
        };
        if let Err(why) = deliver(state_dir, conn, &chat, &mut ask, &session, now) {
            prw_core::log::action(&format!("chat {chat}: {} was not told: {why}", ask.session));
        }
    }
}

fn close_one(conn: &mut Connection, chat: &str, ask: &Ask) -> Result<(), String> {
    put(
        conn,
        chat,
        &Ask {
            state: "replied".into(),
            text: ask.text.clone(),
            session: ask.session.clone(),
            ..*ask
        },
    )
}

/// A told session that did not answer in 10 minutes: one line in the thread.
pub fn late(conn: &mut Connection, now: i64) {
    let Ok(mut query) = conn
        .prepare("SELECT chat, session, n, at, text, state FROM chat_asks WHERE state = 'sent'")
    else {
        return;
    };
    let sent: Vec<(String, Ask)> = query
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                Ask {
                    session: row.get(1)?,
                    n: row.get(2)?,
                    at: row.get(3)?,
                    text: row.get(4)?,
                    state: row.get(5)?,
                },
            ))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default();
    drop(query);
    for (chat, ask) in sent {
        if time::unanswered(ask.at, now) {
            status(
                conn,
                &chat,
                &format!("{} has not answered yet", ask.session),
                now,
            );
            let _ = put(
                conn,
                &chat,
                &Ask {
                    state: "late".into(),
                    ..ask
                },
            );
        }
    }
}

/// The replies of told sessions since your last message, as one line for the chat's session.
pub fn replies_since_you(conn: &Connection, chat: &str) -> String {
    let messages = Chat::messages(conn, chat, 0);
    let from = messages
        .iter()
        .rposition(|one| one["who"] == "you")
        .map_or(0, |at| at + 1);
    messages[from..]
        .iter()
        .filter(|one| one["fields"]["from"].is_string())
        .map(|one| {
            format!(
                "{}: {}",
                one["fields"]["from"].as_str().unwrap_or(""),
                one["text"].as_str().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join(" | ")
}
