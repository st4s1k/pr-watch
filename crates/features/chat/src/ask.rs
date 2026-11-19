//! A chat's asks to the sessions of its card: `prw sessions <chat> tell`. One open ask per session per chat. A session
//! at work gets it when its turn ends, an idle one now, one held by a prompt in its window nothing. The told session
//! asks back with `prw chat <id> ask` (your next answer goes to it) and gives the result with `say`, which closes the
//! ask; both only while its ask is open. Every send is one marked line.

use crate::Error;
use prw_core::chat::Chat;
use prw_core::session::client::Client;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_sessions::record::{Change, Record};
use prw_sessions::Session;
use rusqlite::{params, OptionalExtension, Row};

/// Seconds a told session has to answer.
const NO_ANSWER: i64 = 10 * 60;

/// What became of a try to hand an ask over.
pub enum Delivery {
    Sent,
    Queued,
    Prompt,
}

/// One ask of a chat to a session of its card.
#[derive(Clone)]
pub struct Ask {
    pub chat: String,
    pub session: String,
    pub n: i64,
    pub at: i64,
    pub text: String,
    pub state: String,
}

impl Ask {
    fn of_row(row: &Row) -> rusqlite::Result<Ask> {
        Ok(Ask {
            chat: row.get(0)?,
            session: row.get(1)?,
            n: row.get(2)?,
            at: row.get(3)?,
            text: row.get(4)?,
            state: row.get(5)?,
        })
    }

    fn one_line(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The ask this session holds open from this chat: queued, sent, late or asked back.
    pub fn open(conn: &Connection, chat: &str, session: &str) -> Option<Ask> {
        conn.query_row(
            "SELECT chat, session, n, at, text, state FROM chat_asks WHERE chat = ?1 AND session = ?2 AND state != 'replied'
             ORDER BY n DESC LIMIT 1",
            params![chat, session],
            Self::of_row,
        )
        .optional()
        .ok()
        .flatten()
    }

    /// The asks of every chat in one state.
    fn in_state(conn: &Connection, state: &str) -> Vec<Ask> {
        let Ok(mut query) = conn
            .prepare("SELECT chat, session, n, at, text, state FROM chat_asks WHERE state = ?1")
        else {
            return Vec::new();
        };
        query
            .query_map([state], Self::of_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    fn put(&self, conn: &mut Connection) -> Result<(), Error> {
        let tx = store::Store::write(conn)?;
        tx.execute(
            "INSERT OR REPLACE INTO chat_asks (chat, session, n, at, text, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![self.chat, self.session, self.n, self.at, self.text, self.state],
        )?;
        tx.commit().map_err(Error::Db)
    }

    /// The asks of the chat close (its session ended).
    pub fn close_all(conn: &mut Connection, chat: &str) -> Result<(), Error> {
        let tx = store::Store::write(conn)?;
        tx.execute(
            "UPDATE chat_asks SET state = 'replied' WHERE chat = ?1",
            [chat],
        )?;
        tx.commit().map_err(Error::Db)
    }

    fn close(&self, conn: &mut Connection) -> Result<(), Error> {
        Ask {
            state: "replied".into(),
            ..self.clone()
        }
        .put(conn)
    }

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
        Self::open(conn, chat, &session)
    }

    /// The result of the told session: this ask closes. False when it could not be kept.
    pub fn replied(mut self, conn: &mut Connection) -> bool {
        self.state = "replied".into();
        self.put(conn).is_ok()
    }

    /// The told session asks back: this ask stays open and waits for your answer. False when it could not be kept.
    pub fn asked_back(mut self, conn: &mut Connection, now: i64) -> bool {
        self.state = "asked".into();
        self.at = now;
        self.put(conn).is_ok()
    }

    /// Your answer goes to this ask's session, word for word. `None` when that session ended: the ask closes.
    pub fn answer(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        chat: &Chat,
        text: &str,
        now: i64,
    ) -> Option<Result<String, Error>> {
        let Some(record) = Record::get(conn, &self.session)
            .ok()
            .flatten()
            .filter(|one| one.state != "ended")
        else {
            let _ = self.close(conn);
            return None;
        };
        Some(Self::tell(state_dir, conn, chat, &record, text, now))
    }

    fn mark(&self) -> String {
        format!(
            "[chat {chat} · ask {}] {} (reply with: prw chat {chat} ask \"<question>\" for a question, or prw chat {chat} say \"<result>\" for the result, while this ask is open)",
            self.n,
            Self::one_line(&self.text),
            chat = self.chat,
        )
    }

    fn deliver(
        &mut self,
        state_dir: &StateDir,
        conn: &mut Connection,
        session: &Record,
        now: i64,
    ) -> Result<Delivery, Error> {
        match session.state.as_str() {
            "waits_for_approval" => return Ok(Delivery::Prompt),
            "idle" => {}
            _ => return Ok(Delivery::Queued),
        }
        // taken before the send, so a second sender (the check, while this one runs) finds it taken
        let (was, was_at) = (self.state.clone(), self.at);
        self.state = "sent".into();
        self.at = now;
        self.put(conn)?;
        if let Err(why) = Client::new(state_dir).send(&session.host, &self.mark()) {
            self.state = was;
            self.at = was_at;
            self.put(conn)?;
            return Err(why.into());
        }
        let change = Change {
            state: Some(Session::Working),
            event: "prompt",
            ..Change::default()
        };
        Record::change(conn, &session.id, &change, now)?;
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
    ) -> Result<String, Error> {
        let name = &session.id;
        let mut ask = match Self::open(conn, &chat.id, name) {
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
                let n: i64 = conn.query_row(
                    "SELECT COALESCE(MAX(n), 0) + 1 FROM chat_asks WHERE chat = ?1",
                    [&chat.id],
                    |row| row.get(0),
                )?;
                Ask {
                    chat: chat.id.clone(),
                    session: name.clone(),
                    n,
                    at: now,
                    text: text.to_string(),
                    state: "queued".into(),
                }
            }
        };
        ask.put(conn)?;
        match ask.deliver(state_dir, conn, session, now)? {
            Delivery::Sent | Delivery::Queued => {}
            Delivery::Prompt => {
                Chat::status(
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
        for mut ask in Self::in_state(conn, "queued") {
            let Some(session) = Record::get(conn, &ask.session)
                .ok()
                .flatten()
                .filter(|one| one.state != "ended")
            else {
                let _ = ask.close(conn);
                continue;
            };
            if let Err(why) = ask.deliver(state_dir, conn, &session, now) {
                prw_core::log::action(&format!(
                    "chat {}: {} was not told: {why}",
                    ask.chat, ask.session
                ));
            }
        }
    }

    /// Whether a message sent at `sent` has sat unanswered long enough at `now`.
    pub fn unanswered(sent: i64, now: i64) -> bool {
        now - sent >= NO_ANSWER
    }

    /// A told session that did not answer in 10 minutes: one line in the thread.
    pub fn late(conn: &mut Connection, now: i64) {
        for ask in Self::in_state(conn, "sent") {
            if Self::unanswered(ask.at, now) {
                Chat::status(
                    conn,
                    &ask.chat,
                    &format!("{} has not answered yet", ask.session),
                    now,
                );
                let _ = Ask {
                    state: "late".into(),
                    ..ask
                }
                .put(conn);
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
}

#[cfg(test)]
#[path = "tests/ask.rs"]
mod tests;
