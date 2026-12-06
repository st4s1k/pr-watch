use crate::Error;
use prw_core::a2ui::UserAction;
use prw_core::chat::{Chat, ENDED};
use prw_core::check::Round;
use prw_core::cli::provider::Provider;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::ClientError;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::{Change, Record};
use prw_sessions::Session;
use serde_json::{json, Value};

use crate::ask::Ask;
use crate::attach::Offered;
use crate::context::Context;
use crate::origin::Origin;

const IDLE: i64 = 30 * 60;
pub const IDLE_WHY: &str = "idle for 30 minutes";
const UNTOLD: &str = "untold";

pub struct ChatSession<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: Option<&'a dyn Provider>,
    notifier: Option<&'a dyn Notifier>,
    chat: &'a Chat,
    card: &'a str,
}

impl<'a> ChatSession<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        chat: &'a Chat,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude: Some(claude),
            notifier: Some(notifier),
            chat,
            card: "",
        }
    }

    fn for_sweep(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        chat: &'a Chat,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude: None,
            notifier: None,
            chat,
            card: "",
        }
    }

    #[must_use]
    pub fn with_card(self, card: &'a str) -> Self {
        Self { card, ..self }
    }

    pub fn live(conn: &Connection, chat: &Chat) -> Option<Record> {
        if chat.session.is_empty() {
            return None;
        }
        Record::get(conn, &chat.session)
            .ok()
            .flatten()
            .filter(|record| record.state != "ended")
    }

    pub fn idle_over(last: i64, now: i64) -> bool {
        now - last >= IDLE
    }

    fn deliver(&self, conn: &Connection, line: &str) -> Result<(), ClientError> {
        let Some(record) = Self::live(conn, self.chat) else {
            return Ok(());
        };
        let host = record
            .host
            .parse::<prw_core::SessionId>()
            .map_err(|_| ClientError::NotRunning(record.host.clone()))?;
        self.sessions.send(&host, line)
    }

    pub fn hear(&self, conn: &mut Connection, key: &str, n: i64, line: &str, now: i64) {
        if let Err(why) = self.deliver(conn, line) {
            Chat::mark(conn, &self.chat.id, n, UNTOLD, json!(line));
            Chat::status(
                conn,
                &self.chat.id,
                &format!("Its session did not take the key {key}: {why}. PR Watch sends it again."),
                now,
            );
        }
    }

    fn hear_again(&self, conn: &mut Connection) {
        let id = &self.chat.id;
        if Self::live(conn, self.chat).is_none() {
            return;
        }
        for message in Chat::messages(conn, id, 0) {
            let (Some(n), Some(line)) = (message["n"].as_i64(), message["fields"][UNTOLD].as_str())
            else {
                continue;
            };
            match self.deliver(conn, line) {
                Ok(()) => Chat::mark(conn, id, n, UNTOLD, Value::Null),
                Err(why) => log::action(&format!("chat {id}: {why}")),
            }
        }
    }

    pub fn start(&self, conn: &mut Connection, now: i64) -> Result<bool, Error> {
        let (state_dir, chat) = (self.state_dir, self.chat);
        let origin = Origin::of(state_dir, conn, chat);
        let messages = Chat::messages(conn, &chat.id, 0);
        let input = Context::of(state_dir, chat).text(&origin.first, self.card, &messages);
        let job = Self::job(&origin, &input);
        let resumed = self
            .own_ended(conn)
            .map_or_else(String::new, |record| record.id);
        let (Some(claude), Some(notifier)) = (self.claude, self.notifier) else {
            return Err(Error::NotStarted);
        };
        match Launcher::of(
            state_dir,
            self.sessions,
            self.programs,
            claude,
            notifier,
            None,
        )
        .start_chat(&job, &resumed, Self::named(chat))
        {
            Ok(started) => {
                let (Started::Started(id) | Started::Has(id)) = &started;
                Chat::set(conn, &chat.id, Some(id), "started", "")?;
                Ok(matches!(started, Started::Started(_)))
            }
            Err(why) => {
                Chat::status(
                    conn,
                    &chat.id,
                    &format!("Its session did not start: {why}"),
                    now,
                );
                Err(why.into())
            }
        }
    }

    fn job<'j>(origin: &'j Origin, input: &'j str) -> Job<'j> {
        Job {
            kind: Kind::Chat,
            repo: &origin.repo,
            pr: &origin.pr,
            ticket: &origin.ticket,
            folder: Some(origin.folder.clone()),
            input,
            short: false,
            pass: Pass::Full,
        }
    }

    pub fn name(state_dir: &StateDir, conn: &Connection, chat: &Chat) -> String {
        match Self::named(chat) {
            "" => Self::job(&Origin::of(state_dir, conn, chat), "").name(),
            named => named.into(),
        }
    }

    fn named(chat: &Chat) -> &str {
        chat.args["name"].as_str().unwrap_or("")
    }

    fn own_ended(&self, conn: &Connection) -> Option<Record> {
        Record::get(conn, &self.chat.session)
            .ok()
            .flatten()
            .filter(|record| record.kind == Kind::Chat && record.state == "ended")
    }

    pub fn unfinished(&self, conn: &Connection) -> Option<Record> {
        self.own_ended(conn).filter(|record| {
            record
                .host
                .parse::<prw_core::SessionId>()
                .is_ok_and(|host| self.sessions.info(&host).is_ok())
        })
    }

    pub fn finish(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        record: &Record,
    ) {
        let mut conn = match store::open(&state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => {
                log::action(&format!("{}: its session did not end: {why}", record.id));
                return;
            }
        };
        End::of(state_dir, sessions, programs, None).finish(&mut conn, record);
        let still_ended = Record::get(&conn, &record.id)
            .ok()
            .flatten()
            .is_some_and(|now| now.state == "ended");
        let alive = record
            .host
            .parse::<prw_core::SessionId>()
            .is_ok_and(|host| sessions.info(&host).is_ok());
        if still_ended && alive {
            log::action(&format!("{}: its host did not go", record.id));
        }
    }

    pub fn ensure(&self, conn: &mut Connection, now: i64) -> Result<(Record, bool), Error> {
        if let Some(record) = Self::live(conn, self.chat) {
            return Ok((record, false));
        }
        let made = self.start(conn, now)?;
        let started = Chat::get(conn, &self.chat.id).ok_or(Error::Gone)?;
        Ok((Self::live(conn, &started).ok_or(Error::NotStarted)?, made))
    }

    pub fn send(
        &self,
        conn: &mut Connection,
        text: &str,
        offered: &Offered,
        now: i64,
    ) -> Result<Vec<Value>, Error> {
        let (state_dir, chat) = (self.state_dir, self.chat);
        let since = Ask::replies_since_you(conn, &chat.id);
        let n = Chat::add(
            conn,
            &chat.id,
            "you",
            "say",
            text,
            &json!({"sent": true, "attachments": []}),
            now,
        )?;
        let kept = offered.keep(state_dir, &chat.id, n);
        if !kept.is_empty() {
            Chat::mark(conn, &chat.id, n, "attachments", json!(kept));
        }
        let told = Offered::told(text, &kept);
        let waiting = Ask::waiting(conn, &chat.id);
        if let Some(sent) =
            waiting.and_then(|one| one.answer(self.sessions, conn, chat, &told, now))
        {
            sent?;
            return Ok(Chat::messages(conn, &chat.id, n - 1));
        }
        let typed = if since.is_empty() {
            told
        } else {
            format!("Since your last message: {since}\n{told}")
        };
        let typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        self.type_in(conn, n, &typed, now)
    }

    pub fn act(
        &self,
        conn: &mut Connection,
        label: &str,
        action: &UserAction,
        now: i64,
    ) -> Result<Vec<Value>, Error> {
        let n = Chat::add(
            conn,
            &self.chat.id,
            "you",
            "action",
            label,
            &json!({"sent": true, "a2ui": action.value()}),
            now,
        )?;
        self.type_in(conn, n, &action.line(), now)
    }

    fn type_in(
        &self,
        conn: &mut Connection,
        n: i64,
        typed: &str,
        now: i64,
    ) -> Result<Vec<Value>, Error> {
        let chat = self.chat;
        let (record, in_prompt) = match self.ensure(conn, now) {
            Ok(found) => found,
            Err(why) => {
                Chat::mark(conn, &chat.id, n, "sent", json!(false));
                return Err(why);
            }
        };
        if in_prompt {
            return Ok(Chat::messages(conn, &chat.id, n - 1));
        }
        let host = record
            .host
            .parse::<prw_core::SessionId>()
            .map_err(|_| Error::NotStarted)?;
        self.sessions.send(&host, typed).inspect_err(|why| {
            Chat::status(
                conn,
                &chat.id,
                &format!("Its session did not take your message: {why}"),
                now,
            );
        })?;
        let change = Change {
            state: Some(Session::Working),
            event: "prompt",
            ..Change::default()
        };
        let _ = Record::change(conn, &record.id, &change, now);
        Ok(Chat::messages(conn, &chat.id, n - 1))
    }

    pub fn end(&self, conn: &mut Connection, why: &str, now: i64) -> Result<(), Error> {
        let chat = self.chat;
        if let Some(record) = Self::live(conn, chat) {
            Record::set_state(conn, &record.id, Session::Ended)?;
        }
        Chat::set(conn, &chat.id, None, "stopped", "")?;
        Ask::close_all(conn, &chat.id)?;
        let said = match why {
            IDLE_WHY => "Its session ended after 30 idle minutes.".to_string(),
            "closed by you" => "You closed this chat.".to_string(),
            "stopped by you" => "Its session stopped.".to_string(),
            other => format!("Its session ended: {other}."),
        };
        let again = if why == "closed by you" {
            ""
        } else {
            " Your next message starts it again."
        };
        Chat::status(conn, &chat.id, &format!("{said}{again}"), now);
        Ok(())
    }

    pub fn close(&self, conn: &mut Connection, now: i64) -> Result<(), Error> {
        if self.chat.state == ENDED {
            return Ok(());
        }
        self.end(conn, "closed by you", now)?;
        Ok(Chat::set(conn, &self.chat.id, None, ENDED, "")?)
    }

    pub fn stop(&self, conn: &mut Connection, now: i64) -> Result<(), Error> {
        let chat = self.chat;
        let Some(record) = Self::live(conn, chat) else {
            return Ok(());
        };
        Record::set_state(conn, &record.id, Session::Ended)?;
        Chat::set(conn, &chat.id, None, "stopped", "")?;
        Chat::status(
            conn,
            &chat.id,
            "Its session stopped. Your next message starts it again.",
            now,
        );
        Ok(())
    }

    pub fn sweep(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        conn: &mut Connection,
        now: i64,
    ) {
        for chat in Chat::all(conn) {
            if chat.state != "started" {
                continue;
            }
            let session = ChatSession::for_sweep(state_dir, sessions, programs, &chat);
            let outcome = if Self::live(conn, &chat).is_none() {
                session.end(conn, "its window went", now)
            } else if Self::idle_over(chat.last, now) {
                session.end(conn, IDLE_WHY, now).map(|()| {
                    if let Some(record) = session.unfinished(conn) {
                        End::of(state_dir, sessions, programs, None).finish(conn, &record);
                    }
                })
            } else {
                session.hear_again(conn);
                Ok(())
            };
            if let Err(why) = outcome {
                log::action(&format!("chat {}: {why}", chat.id));
            }
        }
        Ask::deliver_queued(sessions, conn, now);
        Ask::late(conn, now);
    }
}

pub fn sweep(round: &mut Round, sessions: &dyn Sessions, programs: &dyn Programs) {
    ChatSession::sweep(round.state_dir, sessions, programs, round.conn, round.now);
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
