use crate::Error;
use prw_core::log::OrLog;
use prw_core::session::{ClientError, Kind};
use prw_sessions::lane::Lane;
use prw_sessions::record::{Change, Record};
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::wait::Wait;
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::store::{params, AsRx, Db, Row, SqlResult};
use prw_types::SessionId;

const NO_ANSWER: i64 = 10 * 60;

pub enum Delivery {
    Sent,
    Queued,
    Waits(Wait),
}

pub struct PendingAskSend {
    pub host: SessionId,
    pub text: String,
    ask: Ask,
    was: String,
    was_at: i64,
    session_id: SessionId,
    hooked: bool,
}

enum Deliver {
    Done(Delivery),
    Send(Box<PendingAskSend>),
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
    fn of_row(row: &Row) -> SqlResult<Ask> {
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

    pub fn open(conn: &impl AsRx, chat: &str, session: &str) -> Option<Ask> {
        conn.as_rx()
            .query_opt(
                "SELECT chat, session, n, at, text, state FROM chat_asks WHERE chat = ?1 AND session = ?2 AND state != 'replied'
                 ORDER BY n DESC LIMIT 1",
                params![chat, session],
                Self::of_row,
            )
            .ok()
            .flatten()
    }

    fn in_state(conn: &impl AsRx, state: &str) -> Vec<Ask> {
        conn.as_rx()
            .query_map(
                "SELECT chat, session, n, at, text, state FROM chat_asks WHERE state = ?1",
                [state],
                Self::of_row,
            )
            .unwrap_or_default()
    }

    fn put(&self, conn: &mut Db) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO chat_asks (chat, session, n, at, text, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![self.chat, self.session, self.n, self.at, self.text, self.state],
            )
        })?;
        Ok(())
    }

    pub fn close_all(conn: &mut Db, chat: &str) -> Result<(), Error> {
        conn.write(|tx| {
            tx.exec(
                "UPDATE chat_asks SET state = 'replied' WHERE chat = ?1",
                [chat],
            )
        })?;
        Ok(())
    }

    fn close(&self, conn: &mut Db) -> Result<(), Error> {
        Ask {
            state: "replied".into(),
            ..self.clone()
        }
        .put(conn)
    }

    pub fn waiting(conn: &impl AsRx, chat: &str) -> Option<Ask> {
        let session: String = conn
            .as_rx()
            .query_opt(
                "SELECT session FROM chat_asks WHERE chat = ?1 AND state = 'asked' ORDER BY at DESC, n DESC LIMIT 1",
                [chat],
                |row| row.get(0),
            )
            .ok()
            .flatten()?;
        Self::open(conn, chat, &session)
    }

    pub fn replied(mut self, conn: &mut Db) -> bool {
        self.state = "replied".into();
        self.put(conn).is_ok()
    }

    pub fn asked_back(mut self, conn: &mut Db, now: i64) -> bool {
        self.state = "asked".into();
        self.at = now;
        self.put(conn).is_ok()
    }

    pub fn answer(
        &self,
        door: &Sender<'_>,
        conn: &mut Db,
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
            self.close(conn).or_log("close chat ask");
            return None;
        };
        Some(Self::tell(door, conn, chat, &record, text, now))
    }

    pub fn prepare_answer(
        &self,
        conn: &mut Db,
        chat: &Chat,
        text: &str,
        now: i64,
    ) -> Option<Result<Option<PendingAskSend>, Error>> {
        let Some(record) = self
            .session
            .parse()
            .ok()
            .and_then(|id| Record::get(conn, &id).ok().flatten())
            .filter(|one| one.state != "ended")
        else {
            self.close(conn).or_log("close chat ask");
            return None;
        };
        Some(
            Self::prepare_tell(conn, chat, &record, text, now).map(|step| match step {
                Deliver::Done(_) => None,
                Deliver::Send(pending) => Some(*pending),
            }),
        )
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

    fn prepare_deliver(
        &mut self,
        conn: &mut Db,
        session: &Record,
        now: i64,
    ) -> Result<Deliver, Error> {
        let hooked = session.kind != Kind::Mine;
        match session.state.as_str() {
            "waits_for_approval" => return Ok(Deliver::Done(Delivery::Waits(Wait::Approval))),
            "idle" => {}
            _ if hooked => return Ok(Deliver::Done(Delivery::Queued)),
            _ => {}
        }
        let host = session
            .host
            .clone()
            .ok_or_else(|| Error::Client(ClientError::NotRunning(String::new())))?;
        let (was, was_at) = (self.state.clone(), self.at);
        let sent = if Self::answers(session.kind) {
            "sent"
        } else {
            "replied"
        };
        self.state = sent.into();
        self.at = now;
        self.put(conn)?;
        Ok(Deliver::Send(Box::new(PendingAskSend {
            host,
            text: self.mark(session.kind),
            ask: self.clone(),
            was,
            was_at,
            session_id: session.id.clone(),
            hooked,
        })))
    }

    pub fn finish_deliver(
        conn: &mut Db,
        mut pending: PendingAskSend,
        outcome: Result<Sent, ClientError>,
        now: i64,
    ) -> Result<Delivery, Error> {
        if !matches!(outcome, Ok(Sent::Typed)) {
            pending.ask.state = pending.was;
            pending.ask.at = pending.was_at;
            pending.ask.put(conn)?;
        }
        if let Sent::NotNow(wait) = outcome? {
            return Ok(Delivery::Waits(wait));
        }
        if pending.hooked {
            let change = Change {
                state: Some(Session::Working),
                event: "prompt",
                ..Change::default()
            };
            Record::change(conn, &pending.session_id, &change, now)?;
        }
        Ok(Delivery::Sent)
    }

    fn prepare_tell(
        conn: &mut Db,
        chat: &Chat,
        session: &Record,
        text: &str,
        now: i64,
    ) -> Result<Deliver, Error> {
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
                let n: i64 = conn.rx().query_row(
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
        let step = ask.prepare_deliver(conn, session, now)?;
        if let Deliver::Done(Delivery::Waits(wait)) = &step {
            Chat::status(
                conn,
                &chat.id,
                &format!("{name} {wait}; it is sent {}", wait.until()),
                now,
            );
        }
        Ok(step)
    }

    pub fn tell(
        door: &Sender<'_>,
        conn: &mut Db,
        chat: &Chat,
        session: &Record,
        text: &str,
        now: i64,
    ) -> Result<String, Error> {
        let name = &session.id;
        let delivery = match Self::prepare_tell(conn, chat, session, text, now)? {
            Deliver::Done(delivery) => delivery,
            Deliver::Send(pending) => {
                let outcome = door.to_host(&pending.host, &pending.text);
                Self::finish_deliver(conn, *pending, outcome, now)?
            }
        };
        let line = match delivery {
            Delivery::Sent if !Self::answers(session.kind) => format!("Sent to {name}"),
            Delivery::Sent | Delivery::Queued => format!("Queued for {name}"),
            Delivery::Waits(wait) => {
                return Ok(format!(
                    "{name} {wait}; your message is sent {}",
                    wait.until()
                ));
            }
        };
        if Self::answers(session.kind) {
            return Ok(line);
        }
        Ok(format!("{line}; it cannot answer here"))
    }

    pub fn deliver_queued_in<G>(
        door: &Sender<'_>,
        lane: &impl Lane,
        now: i64,
        try_chat: impl Fn(&str) -> Option<G>,
    ) {
        let queued = match lane.read(|conn| Self::in_state(conn, "queued")) {
            Ok(queued) => queued,
            Err(why) => {
                prw_core::log::action(&format!("chat asks: the queue was not read: {why}"));
                return;
            }
        };
        for ask in queued {
            let Some(_flight) = try_chat(&ask.chat) else {
                continue;
            };
            if let Err(why) = Self::deliver_in(door, lane, &ask, now) {
                prw_core::log::action(&format!(
                    "chat {}: {} was not told: {why}",
                    ask.chat, ask.session
                ));
            }
        }
    }

    fn deliver_in(door: &Sender<'_>, lane: &impl Lane, ask: &Ask, now: i64) -> Result<(), Error> {
        let (chat, session, n) = (ask.chat.clone(), ask.session.clone(), ask.n);
        let step =
            lane.write(move |conn| Self::prepare_queued(conn, &chat, &session, n, now))??;
        let Some(pending) = step else {
            return Ok(());
        };
        let outcome = door.to_host(&pending.host, &pending.text);
        lane.write(move |conn| Self::finish_deliver(conn, *pending, outcome, now))??;
        Ok(())
    }

    fn prepare_queued(
        conn: &mut Db,
        chat: &str,
        session: &str,
        n: i64,
        now: i64,
    ) -> Result<Option<Box<PendingAskSend>>, Error> {
        let Some(mut ask) =
            Self::open(conn, chat, session).filter(|one| one.n == n && one.state == "queued")
        else {
            return Ok(None);
        };
        let Some(record) = session
            .parse()
            .ok()
            .and_then(|id| Record::get(conn, &id).ok().flatten())
            .filter(|one| one.state != "ended")
        else {
            ask.close(conn).or_log("close chat ask");
            return Ok(None);
        };
        Ok(match ask.prepare_deliver(conn, &record, now)? {
            Deliver::Done(_) => None,
            Deliver::Send(pending) => Some(pending),
        })
    }

    pub fn unanswered(sent: i64, now: i64) -> bool {
        now - sent >= NO_ANSWER
    }

    pub fn late(conn: &mut Db, now: i64) {
        for ask in Self::in_state(conn, "sent") {
            if Self::unanswered(ask.at, now) {
                Chat::status(
                    conn,
                    &ask.chat,
                    &format!("{} has not answered yet", ask.session),
                    now,
                );
                Ask {
                    state: "late".into(),
                    ..ask
                }
                .put(conn)
                .or_log("late chat ask");
            }
        }
    }

    pub fn replies_since_you(conn: &impl AsRx, chat: &str) -> String {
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
