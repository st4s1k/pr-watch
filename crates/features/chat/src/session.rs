use crate::Error;
use prw_action::a2ui::UserAction;
use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::cli::runson::RunsOn;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::log::{self, OrLog};
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::ClientError;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_sessions::end::End;
use prw_sessions::handover::Handover;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Options, Pass};
use prw_sessions::record::{Change, Record};
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::wait::Wait;
use prw_sessions::Session;
use prw_store::chat::{Chat, ENDED};
use prw_store::check::Round;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use serde_json::{json, Value};

use crate::after_push::{AfterPush, Due, AFTER_PUSH};
use crate::ask::{Ask, PendingAskSend};
use crate::attach::Offered;
use crate::context::Context;
use crate::origin::Origin;

const IDLE: i64 = 30 * 60;
pub const IDLE_WHY: &str = "idle for 30 minutes";
const UNTOLD: &str = "untold";
const HELD: &str = "held";
const CUT: &str = "cut";
const NOT_STARTED: &str = "Its session did not start: ";
const NOT_TAKEN: &str = "Its session did not take your message: ";
const NO_REPLY: &str =
    "\nYour session started again on another model. Nothing waits for you: send no reply now.";

pub struct Typing {
    pub n: i64,
    told: String,
    typed: String,
}

struct DirectTarget {
    host: SessionId,
    session_id: SessionId,
}

pub enum PreparedTyping {
    Done,
    Direct {
        n: i64,
        before: i64,
        host: SessionId,
        typed: String,
        session_id: SessionId,
    },
    Ask {
        before: i64,
        pending: PendingAskSend,
    },
}

#[derive(Clone, Copy)]
pub struct ChatSession<'a> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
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
            claude,
            notifier,
            chat,
            card: "",
        }
    }

    #[must_use]
    pub fn with_card(self, card: &'a str) -> Self {
        Self { card, ..self }
    }

    pub fn found(conn: &Db, chat: &Chat) -> Result<Option<Record>, Error> {
        let Ok(sid) = chat.session.parse() else {
            return Ok(None);
        };
        Ok(Record::get(conn, &sid)?)
    }

    pub fn live(conn: &Db, chat: &Chat) -> Option<Record> {
        Self::found(conn, chat)
            .ok()
            .flatten()
            .filter(|record| record.state != "ended")
    }

    pub fn idle_over(last: i64, now: i64) -> bool {
        now - last >= IDLE
    }

    fn waits(wait: Wait) -> String {
        format!("Its session {wait}. Your message is sent {}.", wait.until())
    }

    fn door(&self) -> Sender<'a> {
        Sender::new(self.state_dir, self.sessions)
    }

    fn deliver(&self, conn: &Db, line: &str) -> Result<Sent, ClientError> {
        let Some(record) = Self::live(conn, self.chat) else {
            return Ok(Sent::Typed);
        };
        let host = record
            .host
            .as_ref()
            .ok_or_else(|| ClientError::NotRunning(String::new()))?;
        self.door().to_host(host, line)
    }

    pub fn hear(&self, conn: &mut Db, key: &str, n: i64, line: &str, now: i64) {
        match self.deliver(conn, line) {
            Ok(Sent::Typed) => {}
            Ok(Sent::NotNow(wait)) => {
                Chat::mark(conn, &self.chat.id, n, UNTOLD, json!(line));
                Chat::status(conn, &self.chat.id, &Self::waits(wait), now);
            }
            Err(why) => {
                Chat::mark(conn, &self.chat.id, n, UNTOLD, json!(line));
                Chat::status(
                    conn,
                    &self.chat.id,
                    &format!(
                        "Its session did not take the key {key}: {why}. PR Watch sends it again."
                    ),
                    now,
                );
            }
        }
    }

    fn hear_again(&self, conn: &mut Db) {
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
                Ok(Sent::Typed) => Chat::mark(conn, id, n, UNTOLD, Value::Null),
                Ok(Sent::NotNow(_)) => {}
                Err(why) => log::action(&format!("chat {id}: {why}")),
            }
        }
    }

    fn wake(&self, conn: &mut Db, due: &Due, now: i64) -> Result<(), Error> {
        let id = &self.chat.id;
        if let Some(said) = &due.unsaid {
            Chat::status(conn, id, &due.thread_line, now);
            Chat::mark(conn, id, due.n, AFTER_PUSH, said.clone());
        }
        let first = due.unsaid.is_some();
        if Self::live(conn, self.chat).is_some() {
            let sent = self.deliver(conn, &due.session_line).inspect_err(|why| {
                if first {
                    let line = format!(
                        "Its session did not take the step: {why}. PR Watch sends it again."
                    );
                    Chat::status(conn, id, &line, now);
                }
            })?;
            if sent != Sent::Typed {
                return Ok(());
            }
        } else {
            self.launch(conn, false, &due.session_line)
                .inspect_err(|why| {
                    if first {
                        self.did_not_start(conn, why, now);
                    }
                })?;
        }
        Chat::mark(conn, id, due.n, AFTER_PUSH, Value::Null);
        Ok(())
    }

    fn did_not_start(&self, conn: &mut Db, why: &Error, now: i64) {
        let line = format!("{NOT_STARTED}{why}");
        Chat::status(conn, &self.chat.id, &line, now);
    }

    fn held(messages: &[Value]) -> impl Iterator<Item = i64> + '_ {
        messages
            .iter()
            .filter(|message| message["fields"][HELD] == true)
            .filter_map(|message| message["n"].as_i64())
    }

    fn first_words(&self, conn: &Db, origin: &Origin, quiet: bool, then: &str) -> String {
        let resumable = self
            .own_ended(conn)
            .is_some_and(|record| record.has_conversation(&origin.folder));
        if quiet && resumable {
            return then.to_string();
        }
        let messages = Chat::messages(conn, &self.chat.id, 0);
        let wait = Context::active_wait(conn, self.chat);
        let extra = format!("{}{wait}", origin.first);
        let context = Context::of(self.state_dir, self.chat).text(&extra, self.card, &messages);
        if quiet {
            format!("{context}{NO_REPLY}")
        } else if then.is_empty() {
            context
        } else {
            format!("{context}\n{then}")
        }
    }

    pub fn start(&self, conn: &mut Db, now: i64) -> Result<bool, Error> {
        self.launch(conn, false, "")
            .inspect_err(|why| self.did_not_start(conn, why, now))
    }

    fn launch(&self, conn: &mut Db, quiet: bool, then: &str) -> Result<bool, Error> {
        let (state_dir, chat) = (self.state_dir, self.chat);
        let origin = Origin::of(state_dir, conn, chat);
        let input = self.first_words(conn, &origin, quiet, then);
        let own = if chat.model.is_empty() && chat.effort.is_empty() {
            Self::model(state_dir, conn, chat).1
        } else {
            RunsOn {
                name: chat.model.clone(),
                effort: chat.effort.clone(),
            }
        };
        Chat::choose(conn, &chat.id, &own.name, &own.effort, false)?;
        let job = Job {
            model: Some(own),
            ..Self::job(&origin, &input)
        };
        let resumed = self.own_ended(conn).map(|record| record.id);
        match Launcher::of(
            state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            None,
        )
        .start_chat(&job, resumed.as_ref(), Self::named(chat))
        {
            Ok(started) => {
                let (Started::Started(id) | Started::Has(id)) = &started;
                Chat::set(conn, &chat.id, Some(id.as_str()), "started", "")?;
                let carried: Vec<i64> = Self::held(&Chat::messages(conn, &chat.id, 0)).collect();
                for n in carried {
                    Chat::mark(conn, &chat.id, n, HELD, Value::Null);
                }
                Ok(matches!(started, Started::Started(_)))
            }
            Err(why) => Err(why.into()),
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
            model: None,
        }
    }

    fn pick(state_dir: &StateDir, conn: &Db, chat: &Chat) -> Pick {
        let pick = Pick::for_state(state_dir, &Settings::of(state_dir), Kind::Chat);
        let pick = Handover::starts_on(conn, state_dir, pick, Kind::Chat, clock::now());
        let kept = Self::found(conn, chat).ok().flatten();
        match kept {
            Some(record) if record.cli != pick.cli => Pick {
                cli: record.cli,
                model: String::new(),
                effort: String::new(),
                why: String::new(),
            },
            _ => pick,
        }
    }

    pub fn model(state_dir: &StateDir, conn: &Db, chat: &Chat) -> (Cli, RunsOn) {
        let pick = Self::pick(state_dir, conn, chat);
        let job = Job {
            kind: Kind::Chat,
            model: Some(RunsOn {
                name: chat.model.clone(),
                effort: chat.effort.clone(),
            }),
            ..Job::default()
        };
        (pick.cli, Options::chosen(&job, state_dir, &pick))
    }

    pub fn face(state_dir: &StateDir, cli: Cli, model: &RunsOn) -> String {
        let models = Models::of(cli, state_dir);
        let name = models
            .list()
            .iter()
            .find(|one| one.id == model.name)
            .map_or("Default", |one| one.name.as_str());
        let effort = Some(model.effort.as_str())
            .filter(|effort| !effort.is_empty())
            .unwrap_or("default");
        format!("{name} \u{b7} {effort}")
    }

    pub fn choose(&self, conn: &mut Db, model: &str, effort: &str, now: i64) -> Result<(), Error> {
        let chat = self.chat;
        if chat.model == model && chat.effort == effort {
            return Ok(());
        }
        let live = Self::live(conn, chat);
        Chat::choose(conn, &chat.id, model, effort, live.is_some())?;
        if live.is_some_and(|record| record.state != "idle") {
            let chosen = Chat::get(conn, &chat.id).ok_or(Error::Gone)?;
            let (cli, model) = Self::model(self.state_dir, conn, &chosen);
            let face = Self::face(self.state_dir, cli, &model);
            let line = format!("Its session starts again on {face} after this reply.");
            Chat::status(conn, &chat.id, &line, now);
        }
        self.restart_if_due(conn, now)
    }

    fn restart_if_due(&self, conn: &mut Db, now: i64) -> Result<(), Error> {
        let chat = Chat::get(conn, &self.chat.id).ok_or(Error::Gone)?;
        let Some(record) =
            Self::live(conn, &chat).filter(|record| chat.restart && record.state == "idle")
        else {
            return Ok(());
        };
        Record::set_state(conn, &record.id, Session::Ended)?;
        Self::finish(self.state_dir, self.sessions, self.programs, &record);
        let (cli, model) = Self::model(self.state_dir, conn, &chat);
        let face = Self::face(self.state_dir, cli, &model);
        Chat::status(
            conn,
            &chat.id,
            &format!("Its session starts again on {face}."),
            now,
        );
        let again = ChatSession {
            chat: &chat,
            ..*self
        };
        let quiet = Self::held(&Chat::messages(conn, &chat.id, 0))
            .next()
            .is_none();
        again
            .launch(conn, quiet, "")
            .inspect_err(|why| again.did_not_start(conn, why, now))
            .map(|_| ())
            .or_else(|why| {
                Chat::set(conn, &chat.id, None, "stopped", "")?;
                Err(why)
            })
    }

    pub fn name(state_dir: &StateDir, conn: &Db, chat: &Chat) -> String {
        match Self::named(chat) {
            "" => Self::job(&Origin::of(state_dir, conn, chat), "").name(),
            named => named.into(),
        }
    }

    fn named(chat: &Chat) -> &str {
        chat.args["name"].as_str().unwrap_or("")
    }

    fn own_ended(&self, conn: &Db) -> Option<Record> {
        Self::found(conn, self.chat)
            .ok()
            .flatten()
            .filter(|record| record.kind == Kind::Chat && record.state == "ended")
    }

    pub fn unfinished(&self, conn: &Db) -> Option<Record> {
        self.own_ended(conn).filter(|record| {
            record
                .host
                .as_ref()
                .is_some_and(|host| self.sessions.info(host).is_ok())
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
            .as_ref()
            .is_some_and(|host| sessions.info(host).is_ok());
        if still_ended && alive {
            log::action(&format!("{}: its host did not go", record.id));
        }
    }

    pub fn ensure(&self, conn: &mut Db, now: i64) -> Result<(Record, bool), Error> {
        if let Some(record) = Self::live(conn, self.chat) {
            return Ok((record, false));
        }
        let made = self.start(conn, now)?;
        let started = Chat::get(conn, &self.chat.id).ok_or(Error::Gone)?;
        Ok((Self::live(conn, &started).ok_or(Error::NotStarted)?, made))
    }

    pub fn store(
        &self,
        conn: &mut Db,
        text: &str,
        offered: &Offered,
        now: i64,
    ) -> Result<(Vec<Value>, Typing), Error> {
        let (state_dir, chat) = (self.state_dir, self.chat);
        crate::chips::Chips::close(conn, &chat.id);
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
        let typed = if since.is_empty() {
            told.clone()
        } else {
            format!("Since your last message: {since}\n{told}")
        };
        let typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        let stored = Chat::messages(conn, &chat.id, n - 1);
        Ok((stored, Typing { n, told, typed }))
    }

    pub fn prepare_type_after(
        &self,
        conn: &mut Db,
        typing: &Typing,
        now: i64,
    ) -> Result<PreparedTyping, Error> {
        let before = Chat::messages(conn, &self.chat.id, typing.n - 1)
            .last()
            .and_then(|one| one["n"].as_i64())
            .unwrap_or(typing.n);
        self.prepare_type_stored(conn, typing, before, now)
            .inspect_err(|why| {
                if !self.said_why(conn, before) {
                    Self::not_taken(conn, &self.chat.id, why, now);
                }
            })
    }

    pub fn send_prepared(
        door: &Sender<'_>,
        prepared: &PreparedTyping,
    ) -> Result<Sent, ClientError> {
        match prepared {
            PreparedTyping::Done => Ok(Sent::Typed),
            PreparedTyping::Direct { host, typed, .. } => door.to_host(host, typed),
            PreparedTyping::Ask { pending, .. } => door.to_host(&pending.host, &pending.text),
        }
    }

    pub fn finish_type_after(
        &self,
        conn: &mut Db,
        prepared: PreparedTyping,
        outcome: Result<Sent, ClientError>,
        now: i64,
    ) -> Result<(), Error> {
        match prepared {
            PreparedTyping::Done => Ok(()),
            PreparedTyping::Direct {
                n,
                before,
                typed,
                session_id,
                ..
            } => match outcome {
                Ok(Sent::Typed) => {
                    Self::mark_working(conn, &session_id, now);
                    Ok(())
                }
                Ok(Sent::NotNow(wait)) => {
                    Chat::mark(conn, &self.chat.id, n, UNTOLD, json!(typed));
                    Chat::status(conn, &self.chat.id, &Self::waits(wait), now);
                    Ok(())
                }
                Err(why) => {
                    let err = Error::from(why);
                    if !self.said_why(conn, before) {
                        Self::not_taken(conn, &self.chat.id, &err, now);
                    }
                    Err(err)
                }
            },
            PreparedTyping::Ask { before, pending } => {
                Ask::finish_deliver(conn, pending, outcome, now)
                    .map(|_| ())
                    .inspect_err(|why| {
                        if !self.said_why(conn, before) {
                            Self::not_taken(conn, &self.chat.id, why, now);
                        }
                    })
            }
        }
    }

    pub fn type_after(&self, conn: &mut Db, typing: &Typing, now: i64) -> Result<(), Error> {
        let prepared = self.prepare_type_after(conn, typing, now)?;
        let outcome = Self::send_prepared(&self.door(), &prepared);
        self.finish_type_after(conn, prepared, outcome, now)
    }

    fn prepare_type_stored(
        &self,
        conn: &mut Db,
        typing: &Typing,
        before: i64,
        now: i64,
    ) -> Result<PreparedTyping, Error> {
        let chat = self.chat;
        if let Some(one) = Ask::waiting(conn, &chat.id) {
            if let Some(prepared) = one.prepare_answer(conn, chat, &typing.told, now) {
                return prepared.map(|pending| match pending {
                    Some(pending) => PreparedTyping::Ask { before, pending },
                    None => PreparedTyping::Done,
                });
            }
        }
        Ok(match self.prepare_type_in(conn, typing.n, now)? {
            Some(target) => PreparedTyping::Direct {
                n: typing.n,
                before,
                host: target.host,
                typed: typing.typed.clone(),
                session_id: target.session_id,
            },
            None => PreparedTyping::Done,
        })
    }

    fn said_why(&self, conn: &Db, after: i64) -> bool {
        Chat::messages(conn, &self.chat.id, after)
            .iter()
            .filter(|one| one["who"] == "app")
            .filter_map(|one| one["text"].as_str())
            .any(|text| text.starts_with(NOT_STARTED) || text.starts_with(NOT_TAKEN))
    }

    pub fn not_taken(conn: &mut Db, id: &str, why: &dyn std::fmt::Display, now: i64) {
        Chat::status(conn, id, &format!("{NOT_TAKEN}{why}"), now);
    }

    pub fn act(
        &self,
        conn: &mut Db,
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

    fn mark_working(conn: &mut Db, session_id: &SessionId, now: i64) {
        let change = Change {
            state: Some(Session::Working),
            event: "prompt",
            ..Change::default()
        };
        Record::change(conn, session_id, &change, now).or_log("chat session prompt");
        prw_sessions::did::Done::start_turn(conn, session_id.as_str(), now)
            .or_log("start session turn");
    }

    fn prepare_type_in(
        &self,
        conn: &mut Db,
        n: i64,
        now: i64,
    ) -> Result<Option<DirectTarget>, Error> {
        let chat = self.chat;
        let (record, in_prompt) = match self.ensure(conn, now) {
            Ok(found) => found,
            Err(why) => {
                Chat::mark(conn, &chat.id, n, "sent", json!(false));
                return Err(why);
            }
        };
        if chat.restart && !in_prompt {
            Chat::mark(conn, &chat.id, n, HELD, json!(true));
            self.restart_if_due(conn, now)
                .inspect_err(|_| Chat::mark(conn, &chat.id, n, "sent", json!(false)))?;
        }
        if in_prompt || chat.restart {
            return Ok(None);
        }
        let host = record.host.ok_or(Error::NotStarted)?;
        Ok(Some(DirectTarget {
            host,
            session_id: record.id,
        }))
    }

    fn type_in(&self, conn: &mut Db, n: i64, typed: &str, now: i64) -> Result<Vec<Value>, Error> {
        if let Some(target) = self.prepare_type_in(conn, n, now)? {
            match self
                .door()
                .to_host(&target.host, typed)
                .inspect_err(|why| Self::not_taken(conn, &self.chat.id, why, now))?
            {
                Sent::Typed => Self::mark_working(conn, &target.session_id, now),
                Sent::NotNow(wait) => {
                    Chat::mark(conn, &self.chat.id, n, UNTOLD, json!(typed));
                    Chat::status(conn, &self.chat.id, &Self::waits(wait), now);
                }
            }
        }
        Ok(Chat::messages(conn, &self.chat.id, n - 1))
    }

    pub fn end(&self, conn: &mut Db, why: &str, now: i64) -> Result<(), Error> {
        self.stopped(conn)?;
        Chat::status(conn, &self.chat.id, &Self::said(why), now);
        Ok(())
    }

    fn stopped(&self, conn: &mut Db) -> Result<(), Error> {
        let chat = self.chat;
        if let Some(record) = Self::live(conn, chat) {
            Record::set_state(conn, &record.id, Session::Ended)?;
            prw_sessions::did::Done::clear(conn, record.id.as_str()).or_log("clear session turn");
        }
        Chat::set(conn, &chat.id, None, "stopped", "")?;
        Ask::close_all(conn, &chat.id)?;
        Ok(())
    }

    fn said(why: &str) -> String {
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
        format!("{said}{again}")
    }

    fn open_turn(messages: &[Value]) -> Option<i64> {
        let said: Vec<&Value> = messages
            .iter()
            .filter(|message| {
                !["status", "changed", "switched", "edited", "compacted"]
                    .contains(&message["kind"].as_str().unwrap_or(""))
            })
            .collect();
        let last = said.last()?;
        if last["who"] != "you" && last["kind"] != "working" {
            return None;
        }
        let asked = said.iter().rposition(|message| message["who"] == "you");
        let marked = match asked {
            Some(at)
                if said[at + 1..]
                    .iter()
                    .all(|message| message["kind"] == "working") =>
            {
                said[at]
            }
            _ => last,
        };
        marked["n"].as_i64()
    }

    fn cut(&self, conn: &mut Db, now: i64) -> Result<(), Error> {
        let id = &self.chat.id;
        let why = self
            .own_ended(conn)
            .map(|record| record.ended_why)
            .filter(|why| !why.is_empty())
            .unwrap_or_else(|| "its reason is unknown".to_string());
        let Some(n) = Self::open_turn(&Chat::messages(conn, id, 0)) else {
            return self.end(conn, &why, now);
        };
        let first = Chat::messages(conn, id, n - 1)
            .first()
            .and_then(|message| message["fields"][CUT].as_str().map(String::from));
        self.stopped(conn)?;
        if let Some(first) = first {
            let line = format!(
                "Its session ended again: {why}. The first time: {first}. Your next message starts it again."
            );
            Chat::status(conn, id, &line, now);
            return Ok(());
        }
        Chat::mark(conn, id, n, CUT, json!(why));
        let line =
            format!("Its session ended: {why}. PR Watch starts it again for your last message.");
        Chat::status(conn, id, &line, now);
        self.launch(conn, false, "").map(|_| ()).or_else(|why| {
            self.did_not_start(conn, &why, now);
            Chat::set(conn, id, None, "stopped", "")?;
            Err(why)
        })
    }

    pub fn close(&self, conn: &mut Db, now: i64) -> Result<(), Error> {
        if self.chat.state == ENDED {
            return Ok(());
        }
        self.end(conn, "closed by you", now)?;
        Ok(Chat::set(conn, &self.chat.id, None, ENDED, "")?)
    }

    pub fn stop(&self, conn: &mut Db, now: i64) -> Result<(), Error> {
        let chat = self.chat;
        let Some(record) = Self::live(conn, chat) else {
            return Ok(());
        };
        Record::set_state(conn, &record.id, Session::Ended)?;
        prw_sessions::did::Done::clear(conn, record.id.as_str()).or_log("clear session turn");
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
        claude: &dyn Provider,
        notifier: &dyn Notifier,
        conn: &mut Db,
        now: i64,
    ) {
        for chat in Chat::all(conn) {
            if chat.state != "started" {
                continue;
            }
            let session = ChatSession::of(state_dir, sessions, programs, claude, notifier, &chat);
            let found = match Self::found(conn, &chat) {
                Ok(found) => found.filter(|record| record.state != "ended"),
                Err(why) => {
                    log::action(&format!(
                        "chat {}: its session was not read: {why}",
                        chat.id
                    ));
                    continue;
                }
            };
            let outcome = if found.is_none() {
                session.cut(conn, now)
            } else if Self::idle_over(chat.last, now) {
                session.end(conn, IDLE_WHY, now).map(|()| {
                    if let Some(record) = session.unfinished(conn) {
                        End::of(state_dir, sessions, programs, None).finish(conn, &record);
                    }
                })
            } else {
                let restarted = session.restart_if_due(conn, now);
                session.hear_again(conn);
                restarted
            };
            if let Err(why) = outcome {
                log::action(&format!("chat {}: {why}", chat.id));
            }
        }
        for open in Chat::all(conn) {
            if open.state == ENDED {
                continue;
            }
            for due in AfterPush::due(conn, &open) {
                let Some(chat) = Chat::get(conn, &open.id) else {
                    break;
                };
                let session =
                    ChatSession::of(state_dir, sessions, programs, claude, notifier, &chat);
                if let Err(why) = session.wake(conn, &due, now) {
                    log::action(&format!("chat {}: {why}", chat.id));
                }
            }
        }
        Ask::deliver_queued(&Sender::new(state_dir, sessions), conn, now);
        Ask::late(conn, now);
    }
}

pub fn sweep(
    round: &mut Round,
    sessions: &dyn Sessions,
    programs: &dyn Programs,
    claude: &dyn Provider,
    notifier: &dyn Notifier,
) {
    ChatSession::sweep(
        round.state_dir,
        sessions,
        programs,
        claude,
        notifier,
        round.conn,
        clock::now(),
    );
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
