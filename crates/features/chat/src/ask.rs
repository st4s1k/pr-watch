use crate::Error;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_sessions::record::{Change, Record};
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::store::{self, Connection};
use rusqlite::{params, OptionalExtension, Row};

const NO_ANSWER: i64 = 10 * 60;

pub enum Delivery {
    Sent,
    Queued,
    Prompt,
}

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
        store::Store::write(conn, |tx| {
            tx.execute(
                "INSERT OR REPLACE INTO chat_asks (chat, session, n, at, text, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![self.chat, self.session, self.n, self.at, self.text, self.state],
            )
        })?;
        Ok(())
    }

    pub fn close_all(conn: &mut Connection, chat: &str) -> Result<(), Error> {
        store::Store::write(conn, |tx| {
            tx.execute(
                "UPDATE chat_asks SET state = 'replied' WHERE chat = ?1",
                [chat],
            )
        })?;
        Ok(())
    }

    fn close(&self, conn: &mut Connection) -> Result<(), Error> {
        Ask {
            state: "replied".into(),
            ..self.clone()
        }
        .put(conn)
    }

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

    pub fn replied(mut self, conn: &mut Connection) -> bool {
        self.state = "replied".into();
        self.put(conn).is_ok()
    }

    pub fn asked_back(mut self, conn: &mut Connection, now: i64) -> bool {
        self.state = "asked".into();
        self.at = now;
        self.put(conn).is_ok()
    }

    pub fn answer(
        &self,
        sessions: &dyn Sessions,
        conn: &mut Connection,
        chat: &Chat,
        text: &str,
        now: i64,
    ) -> Option<Result<String, Error>> {
        let Some(record) = self
            .session
            .parse()
            .ok()
            .and_then(|id| Record::get(conn, &id).ok().flatten())
            .filter(|one| one.state != "ended")
        else {
            let _ = self.close(conn);
            return None;
        };
        Some(Self::tell(sessions, conn, chat, &record, text, now))
    }

    fn answers(kind: Kind) -> bool {
        match kind {
            Kind::Plan | Kind::Build | Kind::Chat => true,
            Kind::Review
            | Kind::Fix
            | Kind::Conflict
            | Kind::Check
            | Kind::Local
            | Kind::Watch
            | Kind::Mine => false,
        }
    }

    fn mark(&self, kind: Kind) -> String {
        let words = Self::one_line(&self.text);
        let chat = &self.chat;
        if !Self::answers(kind) {
            return format!("[chat {chat}] {words} (no reply is expected)");
        }
        format!(
            "[chat {chat} · ask {}] {words} (reply with: ticket-workflow chat {chat} ask \"<question>\" for a question, or ticket-workflow chat {chat} say \"<result>\" for the result, while this ask is open)",
            self.n,
        )
    }

    fn deliver(
        &mut self,
        sessions: &dyn Sessions,
        conn: &mut Connection,
        session: &Record,
        now: i64,
    ) -> Result<Delivery, Error> {
        let hooked = session.kind != Kind::Mine;
        match session.state.as_str() {
            "waits_for_approval" => return Ok(Delivery::Prompt),
            "idle" => {}
            _ if hooked => return Ok(Delivery::Queued),
            _ => {}
        }
        let (was, was_at) = (self.state.clone(), self.at);
        let sent = if Self::answers(session.kind) {
            "sent"
        } else {
            "replied"
        };
        self.state = sent.into();
        self.at = now;
        self.put(conn)?;
        let outcome = session
            .host
            .as_ref()
            .ok_or_else(|| {
                crate::Error::Client(prw_core::session::ClientError::NotRunning(String::new()))
            })
            .and_then(|host| {
                sessions
                    .send(host, &self.mark(session.kind))
                    .map_err(Into::into)
            });
        if let Err(why) = outcome {
            self.state = was;
            self.at = was_at;
            self.put(conn)?;
            return Err(why);
        }
        if hooked {
            let change = Change {
                state: Some(Session::Working),
                event: "prompt",
                ..Change::default()
            };
            Record::change(conn, &session.id, &change, now)?;
        }
        Ok(Delivery::Sent)
    }

    pub fn tell(
        sessions: &dyn Sessions,
        conn: &mut Connection,
        chat: &Chat,
        session: &Record,
        text: &str,
        now: i64,
    ) -> Result<String, Error> {
        let name = &session.id;
        let mut ask = match Self::open(conn, &chat.id, name.as_str()) {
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
                    session: name.to_string(),
                    n,
                    at: now,
                    text: text.to_string(),
                    state: "queued".into(),
                }
            }
        };
        ask.put(conn)?;
        let line = match ask.deliver(sessions, conn, session, now)? {
            Delivery::Sent if !Self::answers(session.kind) => format!("Sent to {name}"),
            Delivery::Sent | Delivery::Queued => format!("Queued for {name}"),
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
        };
        if Self::answers(session.kind) {
            return Ok(line);
        }
        Ok(format!("{line}; it cannot answer here"))
    }

    pub fn deliver_queued(sessions: &dyn Sessions, conn: &mut Connection, now: i64) {
        for mut ask in Self::in_state(conn, "queued") {
            let Some(session) = ask
                .session
                .parse()
                .ok()
                .and_then(|id| Record::get(conn, &id).ok().flatten())
                .filter(|one| one.state != "ended")
            else {
                let _ = ask.close(conn);
                continue;
            };
            if let Err(why) = ask.deliver(sessions, conn, &session, now) {
                prw_core::log::action(&format!(
                    "chat {}: {} was not told: {why}",
                    ask.chat, ask.session
                ));
            }
        }
    }

    pub fn unanswered(sent: i64, now: i64) -> bool {
        now - sent >= NO_ANSWER
    }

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
