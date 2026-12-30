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
use prw_core::session::{ClientError, Kind, Life};
use prw_core::sessions::Sessions;
use prw_sessions::end::End;
use prw_sessions::handover::Handover;
use prw_sessions::hosted::Hosted;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Options, Pass};
use prw_sessions::record::{Change, Record};
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::unreadrow::UnreadRow;
use prw_sessions::wait::Wait;
use prw_sessions::Session;
use prw_store::chat::{Chat, ENDED};
use prw_store::check::Round;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use serde_json::{json, Value};

use crate::after_push::{Due, AFTER_PUSH};
use crate::ask::{Ask, PendingAskSend};
use crate::attach::Offered;
use crate::chatsweep::Sweep;
use crate::context::Context;
use crate::first_words::FirstWords;
use crate::kept::{Kept, HELD, UNTOLD};
use crate::origin::Origin;

const IDLE: i64 = 30 * 60;
pub const IDLE_WHY: &str = "idle for 30 minutes";
const STUCK: i64 = 2 * 3600;
const STUCK_WHY: &str = "no sign of life for 2 hours";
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
        closed_ns: Vec<i64>,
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

    fn found(conn: &Db, chat: &Chat) -> Result<Option<Record>, Error> {
        let Ok(sid) = chat.session.parse() else {
            return Ok(None);
        };
        Ok(Record::get(conn, &sid)?)
    }

    fn live_row(conn: &Db, chat: &Chat) -> Result<Option<Result<Record, UnreadRow>>, Error> {
        let Ok(sid) = chat.session.parse() else {
            return Ok(None);
        };
        Record::get_live(conn, &sid).map_err(Error::Unread)
    }

    pub(crate) fn read_live(conn: &Db, chat: &Chat) -> Result<Option<Record>, Error> {
        Self::live_row(conn, chat)?
            .transpose()
            .map_err(|row| Error::Damaged(Box::new(row)))
    }

    fn live_in(&self, lane: &impl Lane) -> Result<Option<Record>, Error> {
        lane.read(|conn| Self::read_live(conn, self.chat))
            .map_err(Error::Unread)?
    }

    pub fn live(conn: &Db, chat: &Chat) -> Option<Record> {
        Self::read_live(conn, chat).ok().flatten()
    }

    pub fn idle_over(last: i64, now: i64) -> bool {
        now - last >= IDLE
    }

    pub fn quiet_why(record: &Record, last: i64, now: i64) -> Option<&'static str> {
        if record.state == "working" {
            return (now - record.beat().max(last) >= STUCK).then_some(STUCK_WHY);
        }
        Self::idle_over(last, now).then_some(IDLE_WHY)
    }

    fn waits(wait: Wait) -> String {
        format!("Its session {wait}. Your message is sent {}.", wait.until())
    }

    fn door(&self) -> Sender<'a> {
        Sender::new(self.state_dir, self.sessions)
    }

    fn deliver(&self, record: &Record, line: &str) -> Result<Sent, ClientError> {
        let host = record
            .host
            .as_ref()
            .ok_or_else(|| ClientError::NotRunning(String::new()))?;
        self.door().to_host(host, line)
    }

    pub fn hear(&self, lane: &impl Lane, key: &str, n: i64, line: &str, now: i64) {
        let said = match self.live_in(lane) {
            Ok(None) => return,
            Ok(Some(record)) => match self.deliver(&record, line) {
                Ok(Sent::Typed) => return,
                Ok(Sent::NotNow(wait)) => Some(Self::waits(wait)),
                Err(why) => Some(format!(
                    "Its session did not take the key {key}: {why}. PR Watch sends it again."
                )),
            },
            Err(why) => {
                why.log_for(&self.chat.id);
                None
            }
        };
        let (id, line) = (self.chat.id.clone(), line.to_string());
        lane.write(move |conn| {
            Chat::mark(conn, &id, n, UNTOLD, json!(line));
            if let Some(said) = said {
                Chat::status(conn, &id, &said, now);
            }
        })
        .or_log("chat untold line");
    }

    fn say(&self, lane: &impl Lane, line: String, now: i64) {
        let id = self.chat.id.clone();
        lane.write(move |conn| Chat::status(conn, &id, &line, now))
            .or_log("chat status line");
    }

    fn mark(&self, lane: &impl Lane, n: i64, name: &'static str, value: Value) {
        let id = self.chat.id.clone();
        lane.write(move |conn| Chat::mark(conn, &id, n, name, value))
            .or_log("chat mark");
    }

    fn try_mark(
        &self,
        lane: &impl Lane,
        n: i64,
        name: &'static str,
        value: Value,
    ) -> Result<(), Error> {
        let id = self.chat.id.clone();
        lane.write(move |conn| {
            conn.write(|tx| {
                let fields: Option<String> = tx.query_opt(
                    "SELECT fields FROM chat_messages WHERE chat = ?1 AND n = ?2",
                    store::params![id, n],
                    |row| row.get(0),
                )?;
                let mut fields: Value = fields
                    .and_then(|text| serde_json::from_str(&text).ok())
                    .unwrap_or_else(|| json!({}));
                fields[name] = value;
                tx.exec(
                    "UPDATE chat_messages SET fields = ?3 WHERE chat = ?1 AND n = ?2",
                    store::params![id, n, fields.to_string()],
                )
            })
        })??;
        Ok(())
    }

    pub(crate) fn hear_again_in(&self, lane: &impl Lane) -> Result<(), Error> {
        let id = &self.chat.id;
        let Some(record) = self.live_in(lane)? else {
            return Ok(());
        };
        for (n, line) in lane.read(|conn| Kept::untold(conn, id))? {
            match self.deliver(&record, &line) {
                Ok(Sent::Typed) => self.mark(lane, n, UNTOLD, Value::Null),
                Ok(Sent::NotNow(_)) => {}
                Err(why) => log::action(&format!("chat {id}: {why}")),
            }
        }
        Ok(())
    }

    pub(crate) fn wake_in(&self, lane: &impl Lane, due: &Due, now: i64) -> Result<(), Error> {
        if let Some(said) = due.unsaid.clone() {
            let (line, n, id) = (due.thread_line.clone(), due.n, self.chat.id.clone());
            lane.write(move |conn| {
                Chat::status(conn, &id, &line, now);
                Chat::mark(conn, &id, n, AFTER_PUSH, said);
            })?;
        }
        let first = due.unsaid.is_some();
        if let Some(record) = self.live_in(lane)? {
            let sent = self
                .deliver(&record, &due.session_line)
                .inspect_err(|why| {
                    if first {
                        let line = format!(
                            "Its session did not take the step: {why}. PR Watch sends it again."
                        );
                        self.say(lane, line, now);
                    }
                })?;
            if sent != Sent::Typed {
                return Ok(());
            }
        } else {
            let launched = self.launch(lane, false, &due.session_line);
            launched.inspect_err(|why| {
                if first {
                    self.did_not_start(lane, why, now);
                }
            })?;
        }
        self.mark(lane, due.n, AFTER_PUSH, Value::Null);
        Ok(())
    }

    pub fn wake_with(&self, lane: &impl Lane, n: i64, prompt: &str, now: i64) -> Result<(), Error> {
        if let Some(record) = self.live_in(lane)? {
            let line = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
            match self.deliver(&record, &line) {
                Ok(Sent::Typed) => {
                    let session_id = record.id;
                    lane.write(move |conn| Self::mark_working(conn, &session_id, now))
                        .or_log("chat working");
                    Ok(())
                }
                Ok(Sent::NotNow(wait)) => {
                    self.try_mark(lane, n, UNTOLD, json!(line))?;
                    self.say(lane, Self::waits(wait), now);
                    Ok(())
                }
                Err(why) => {
                    log::action(&format!("chat {}: {why}", self.chat.id));
                    self.try_mark(lane, n, UNTOLD, json!(line))?;
                    Self::not_taken(lane, &self.chat.id, &why, now);
                    Ok(())
                }
            }
        } else {
            self.launch(lane, false, prompt)
                .inspect_err(|why| self.did_not_start(lane, why, now))?;
            Ok(())
        }
    }

    fn did_not_start(&self, lane: &impl Lane, why: &Error, now: i64) {
        self.say(lane, format!("{NOT_STARTED}{why}"), now);
    }

    fn first_words(&self, conn: &Db, origin: &Origin, quiet: bool, then: &str) -> FirstWords {
        let resumable = self
            .own_ended(conn)
            .is_some_and(|record| record.has_conversation(&origin.folder));
        if quiet && resumable {
            return FirstWords::giving_nothing(then.to_string());
        }
        let messages = Chat::messages(conn, &self.chat.id, 0);
        let wait = Context::active_wait(conn, self.chat);
        let slack = Context::slack_threads(conn, self.state_dir, self.chat);
        let extra = format!("{}{wait}{slack}", origin.first);
        let words = Context::of(self.state_dir, self.chat).text(&extra, self.card, &messages);
        if quiet {
            FirstWords::giving_nothing(format!("{}{NO_REPLY}", words.text))
        } else if then.is_empty() {
            words
        } else {
            FirstWords {
                text: format!("{}\n{then}", words.text),
                ..words
            }
        }
    }

    pub fn start(&self, lane: &impl Lane, now: i64) -> Result<bool, Error> {
        self.launch(lane, false, "")
            .inspect_err(|why| self.did_not_start(lane, why, now))
    }

    fn launch(&self, lane: &impl Lane, quiet: bool, then: &str) -> Result<bool, Error> {
        let (state_dir, chat) = (self.state_dir, self.chat);
        let (origin, words, own, resumed) = lane.read(|conn| {
            let origin = Origin::of(state_dir, conn, chat);
            let words = self.first_words(conn, &origin, quiet, then);
            let own = if chat.model.is_empty() && chat.effort.is_empty() {
                Self::model(state_dir, conn, chat).1
            } else {
                RunsOn {
                    name: chat.model.clone(),
                    effort: chat.effort.clone(),
                    executor: String::new(),
                }
            };
            let resumed = self.own_ended(conn).map(|record| record.id);
            (origin, words, own, resumed)
        })?;
        let (id, name, effort) = (chat.id.clone(), own.name.clone(), own.effort.clone());
        lane.write(move |conn| Chat::choose(conn, &id, &name, &effort, false))??;
        let job = Job {
            model: Some(own),
            ..Self::job(&origin, &words.text)
        };
        let started = Launcher::of(
            state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
        )
        .start_chat(&job, resumed.as_ref(), Self::named(chat))?;
        let (session, given, made) = match started {
            Started::Started(session) => (session, words.gives, true),
            Started::Has(session) => (session, Vec::new(), false),
        };
        let id = chat.id.clone();
        lane.write(move |conn| Self::started(conn, &id, session.as_str(), &given))??;
        Ok(made)
    }

    fn started(conn: &mut Db, id: &str, session: &str, given: &[i64]) -> Result<(), Error> {
        Chat::set(conn, id, Some(session), "started", "")?;
        Kept::clear(conn, id, given);
        Ok(())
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
            Some(record) if record.cli != pick.cli => Pick::plain(record.cli),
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
                executor: String::new(),
            }),
            ..Job::default()
        };
        (pick.cli, Options::chosen(&job, state_dir, &pick))
    }

    pub fn choose(
        &self,
        lane: &impl Lane,
        model: &str,
        effort: &str,
        now: i64,
    ) -> Result<(), Error> {
        let chat = self.chat;
        if chat.model == model && chat.effort == effort {
            return Ok(());
        }
        let live = self.live_in(lane)?;
        let (id, model, effort) = (chat.id.clone(), model.to_string(), effort.to_string());
        let was_live = live.is_some();
        lane.write(move |conn| Chat::choose(conn, &id, &model, &effort, was_live))??;
        if live.is_some_and(|record| record.state != "idle") {
            let line = lane.read(|conn| {
                let chosen = Chat::get(conn, &chat.id).ok_or(Error::Gone)?;
                let (cli, model) = Self::model(self.state_dir, conn, &chosen);
                let face = Models::face(self.state_dir, cli, &model);
                Ok::<_, Error>(format!(
                    "Its session starts again on {face} after this reply."
                ))
            })??;
            self.say(lane, line, now);
        }
        self.restart_if_due(lane, now)
    }

    pub(crate) fn restart_if_due(&self, lane: &impl Lane, now: i64) -> Result<(), Error> {
        let (chat, record) = lane
            .read(|conn| {
                let chat = Chat::get(conn, &self.chat.id).ok_or(Error::Gone)?;
                let record = Self::read_live(conn, &chat)?;
                Ok::<_, Error>((chat, record))
            })
            .map_err(Error::Unread)??;
        let Some(record) = record.filter(|record| chat.restart && record.state == "idle") else {
            return Ok(());
        };
        let (rid, began) = (record.id.clone(), record.began);
        let ended = lane.write(move |conn| {
            let idle = Record::get(conn, &rid)?
                .is_some_and(|kept| kept.began == began && kept.state == "idle");
            if idle {
                Record::set_state(conn, &rid, Session::Ended)?;
            }
            Ok::<_, prw_sessions::Error>(idle)
        })??;
        if !ended {
            return Ok(());
        }
        self.finish_in(lane, &record.hosted())?;
        let again = ChatSession {
            chat: &chat,
            ..*self
        };
        let (line, quiet) = lane.read(|conn| {
            let (cli, model) = Self::model(self.state_dir, conn, &chat);
            let face = Models::face(self.state_dir, cli, &model);
            let quiet = !Chat::messages(conn, &chat.id, 0).iter().any(Kept::is_held);
            (format!("Its session starts again on {face}."), quiet)
        })?;
        again.say(lane, line, now);
        let id = chat.id.clone();
        again
            .launch(lane, quiet, "")
            .inspect_err(|why| again.did_not_start(lane, why, now))
            .map(|_| ())
            .or_else(|why| {
                lane.write(move |conn| Chat::set(conn, &id, None, "stopped", ""))??;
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

    pub fn unfinished(&self, conn: &Db) -> Result<Option<Hosted>, Error> {
        let Ok(sid) = self.chat.session.parse() else {
            return Ok(None);
        };
        Ok(Hosted::ended_chat(conn, &sid)?.filter(|ended| {
            ended
                .host
                .as_ref()
                .is_some_and(|host| self.sessions.life(host) != Life::Gone)
        }))
    }

    pub fn finish(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        ended: &Hosted,
    ) {
        let mut conn = match store::open(&state_dir.db()) {
            Ok(conn) => conn,
            Err(why) => {
                log::action(&format!("{}: its session did not end: {why}", ended.id));
                return;
            }
        };
        End::of(state_dir, sessions, programs).finish(&mut conn, ended);
    }

    fn finish_in(&self, lane: &impl Lane, ended: &Hosted) -> Result<(), Error> {
        let end = End::of(self.state_dir, self.sessions, self.programs);
        end.finish_host(ended);
        lane.read(|conn| end.clean_up(conn, &ended.id))?;
        Ok(())
    }

    pub fn ensure(&self, lane: &impl Lane, now: i64) -> Result<(Record, bool), Error> {
        if let Some(record) = self.live_in(lane)? {
            return Ok((record, false));
        }
        let made = self.start(lane, now)?;
        let started = lane.read(|conn| {
            let chat = Chat::get(conn, &self.chat.id).ok_or(Error::Gone)?;
            Self::read_live(conn, &chat)?.ok_or(Error::NotStarted)
        })??;
        Ok((started, made))
    }

    pub fn store(
        conn: &mut Db,
        state_dir: &StateDir,
        chat: &str,
        text: &str,
        offered: &Offered,
        now: i64,
    ) -> Result<(Vec<Value>, Typing), Error> {
        crate::chips::Chips::close(conn, chat);
        let since = Ask::replies_since_you(conn, chat);
        let n = Chat::add(
            conn,
            chat,
            "you",
            "say",
            text,
            &json!({"sent": true, "attachments": []}),
            now,
        )?;
        let kept = offered.keep(state_dir, chat, n);
        if !kept.is_empty() {
            Chat::mark(conn, chat, n, "attachments", json!(kept));
        }
        let told = Offered::told(text, &kept);
        let typed = if since.is_empty() {
            told.clone()
        } else {
            format!("Since your last message: {since}\n{told}")
        };
        let typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        let stored = Chat::messages(conn, chat, n - 1);
        Ok((stored, Typing { n, told, typed }))
    }

    pub fn prepare_type_after(
        &self,
        lane: &impl Lane,
        typing: &Typing,
        now: i64,
    ) -> Result<PreparedTyping, Error> {
        let id = &self.chat.id;
        let before = lane.read(|conn| {
            Chat::messages(conn, id, typing.n - 1)
                .last()
                .and_then(|one| one["n"].as_i64())
                .unwrap_or(typing.n)
        })?;
        self.prepare_type_stored(lane, typing, before, now)
            .inspect_err(|why| {
                if !lane
                    .read(|conn| Self::said_why(conn, id, before))
                    .unwrap_or(false)
                {
                    Self::not_taken(lane, id, why, now);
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
        lane: &impl Lane,
        prepared: PreparedTyping,
        outcome: Result<Sent, ClientError>,
        now: i64,
    ) -> Result<(), Error> {
        let id = self.chat.id.clone();
        lane.write(move |conn| Self::finished_typing(conn, &id, prepared, outcome, now))?
    }

    fn finished_typing(
        conn: &mut Db,
        id: &str,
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
                closed_ns,
                session_id,
                ..
            } => match outcome {
                Ok(Sent::Typed) => {
                    Self::mark_working(conn, &session_id, now);
                    Kept::clear_closed(conn, id, &closed_ns);
                    Ok(())
                }
                Ok(Sent::NotNow(wait)) => {
                    Chat::mark(conn, id, n, UNTOLD, json!(typed));
                    Kept::clear_closed(conn, id, &closed_ns);
                    Chat::status(conn, id, &Self::waits(wait), now);
                    Ok(())
                }
                Err(why) => {
                    let err = Error::from(why);
                    if !Self::said_why(conn, id, before) {
                        Chat::status(conn, id, &format!("{NOT_TAKEN}{err}"), now);
                    }
                    Err(err)
                }
            },
            PreparedTyping::Ask { before, pending } => {
                Ask::finish_deliver(conn, pending, outcome, now)
                    .map(|_| ())
                    .inspect_err(|why| {
                        if !Self::said_why(conn, id, before) {
                            Chat::status(conn, id, &format!("{NOT_TAKEN}{why}"), now);
                        }
                    })
            }
        }
    }

    pub fn type_after(&self, lane: &impl Lane, typing: &Typing, now: i64) -> Result<(), Error> {
        let prepared = self.prepare_type_after(lane, typing, now)?;
        let outcome = Self::send_prepared(&self.door(), &prepared);
        self.finish_type_after(lane, prepared, outcome, now)
    }

    fn prepare_type_stored(
        &self,
        lane: &impl Lane,
        typing: &Typing,
        before: i64,
        now: i64,
    ) -> Result<PreparedTyping, Error> {
        let (chat, told) = (self.chat.clone(), typing.told.clone());
        let answered = lane.write(move |conn| {
            Ask::waiting(conn, &chat.id)?.prepare_answer(conn, &chat, &told, now)
        })?;
        if let Some(prepared) = answered {
            return prepared.map(|pending| match pending {
                Some(pending) => PreparedTyping::Ask { before, pending },
                None => PreparedTyping::Done,
            });
        }
        Ok(match self.prepare_type_in(lane, typing.n, now)? {
            Some(target) => {
                let (closed_ns, typed) = self.with_closed_widgets(lane, &typing.typed)?;
                PreparedTyping::Direct {
                    n: typing.n,
                    before,
                    host: target.host,
                    typed,
                    closed_ns,
                    session_id: target.session_id,
                }
            }
            None => PreparedTyping::Done,
        })
    }

    fn closed_widgets_notice(ids: &[String]) -> String {
        match ids {
            [] => String::new(),
            [one] => format!(
                "Closed widget {one} (its buttons are gone; send a new widget to offer buttons again)."
            ),
            many => format!(
                "Closed widgets {} (their buttons are gone; send a new widget to offer buttons again).",
                many.join(", ")
            ),
        }
    }

    fn with_closed_widgets(
        &self,
        lane: &impl Lane,
        typed: &str,
    ) -> Result<(Vec<i64>, String), Error> {
        let id = &self.chat.id;
        let closed = lane.read(|conn| Kept::closed_untold(conn, id))?;
        if closed.is_empty() {
            return Ok((Vec::new(), typed.to_string()));
        }
        let mut ns = Vec::with_capacity(closed.len());
        let mut ids = Vec::new();
        for (n, surface_id) in closed {
            ns.push(n);
            if !ids.contains(&surface_id) {
                ids.push(surface_id);
            }
        }
        let notice = Self::closed_widgets_notice(&ids);
        Ok((ns, format!("{notice} {typed}")))
    }

    fn said_why(conn: &Db, id: &str, after: i64) -> bool {
        Chat::messages(conn, id, after)
            .iter()
            .filter(|one| one["who"] == "app")
            .filter_map(|one| one["text"].as_str())
            .any(|text| text.starts_with(NOT_STARTED) || text.starts_with(NOT_TAKEN))
    }

    pub fn not_taken(lane: &impl Lane, id: &str, why: &dyn std::fmt::Display, now: i64) {
        let (id, line) = (id.to_string(), format!("{NOT_TAKEN}{why}"));
        lane.write(move |conn| Chat::status(conn, &id, &line, now))
            .or_log("chat not taken line");
    }

    pub fn act(
        &self,
        lane: &impl Lane,
        label: &str,
        action: &UserAction,
        now: i64,
    ) -> Result<Vec<Value>, Error> {
        let (id, label, shown) = (self.chat.id.clone(), label.to_string(), action.value());
        let n = lane.write(move |conn| {
            Chat::add(
                conn,
                &id,
                "you",
                "action",
                &label,
                &json!({"sent": true, "a2ui": shown}),
                now,
            )
        })??;
        self.type_in(lane, n, &action.line(), now)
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
        lane: &impl Lane,
        n: i64,
        now: i64,
    ) -> Result<Option<DirectTarget>, Error> {
        let chat = self.chat;
        let (record, in_prompt) = match self.ensure(lane, now) {
            Ok(found) => found,
            Err(why) => {
                self.mark(lane, n, "sent", json!(false));
                return Err(why);
            }
        };
        if chat.restart && !in_prompt {
            self.mark(lane, n, HELD, json!(true));
            match self.restart_if_due(lane, now) {
                Err(why) if why.is_unread() => why.log_for(&chat.id),
                done => done.inspect_err(|_| self.mark(lane, n, "sent", json!(false)))?,
            }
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

    fn type_in(
        &self,
        lane: &impl Lane,
        n: i64,
        typed: &str,
        now: i64,
    ) -> Result<Vec<Value>, Error> {
        let id = &self.chat.id;
        if let Some(target) = self.prepare_type_in(lane, n, now)? {
            let (closed_ns, typed) = self.with_closed_widgets(lane, typed)?;
            match self
                .door()
                .to_host(&target.host, &typed)
                .inspect_err(|why| Self::not_taken(lane, id, why, now))?
            {
                Sent::Typed => {
                    let (id, session_id) = (id.clone(), target.session_id);
                    lane.write(move |conn| {
                        Self::mark_working(conn, &session_id, now);
                        Kept::clear_closed(conn, &id, &closed_ns);
                    })?;
                }
                Sent::NotNow(wait) => {
                    let (id, line) = (id.clone(), Self::waits(wait));
                    lane.write(move |conn| {
                        Chat::mark(conn, &id, n, UNTOLD, json!(typed));
                        Kept::clear_closed(conn, &id, &closed_ns);
                        Chat::status(conn, &id, &line, now);
                    })
                    .or_log("chat untold action");
                }
            }
        }
        Ok(lane.read(|conn| Chat::messages(conn, id, n - 1))?)
    }

    pub fn end(conn: &mut Db, chat: &Chat, why: &str, now: i64) -> Result<(), Error> {
        Self::stopped(conn, chat)?;
        Chat::status(conn, &chat.id, &Self::said(why), now);
        Ok(())
    }

    fn end_live(conn: &mut Db, chat: &Chat) -> Result<bool, Error> {
        let live = Self::live_row(conn, chat).map_err(|why| Error::NotStopped(Box::new(why)))?;
        let id = match live {
            None => return Ok(false),
            Some(Ok(record)) => {
                Record::set_state(conn, &record.id, Session::Ended)?;
                record.id.to_string()
            }
            Some(Err(damaged)) => {
                damaged.log_once();
                if !damaged.end(conn)? {
                    return Ok(false);
                }
                damaged.id
            }
        };
        prw_sessions::did::Done::clear(conn, &id).or_log("clear session turn");
        Ok(true)
    }

    fn stopped(conn: &mut Db, chat: &Chat) -> Result<(), Error> {
        Self::end_live(conn, chat)?;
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

    fn pinned(conn: &Db, chat: &Chat) -> bool {
        Chat::get(conn, &chat.id).is_some_and(|kept| {
            kept.state == "started" && kept.session == chat.session && kept.last == chat.last
        })
    }

    pub(crate) fn cut_in(&self, lane: &impl Lane, now: i64) -> Result<(), Error> {
        let (why, turn) = lane.read(|conn| {
            let id = &self.chat.id;
            let why = self
                .own_ended(conn)
                .map(|record| record.ended_why)
                .filter(|why| !why.is_empty())
                .unwrap_or_else(|| "its reason is unknown".to_string());
            let turn = Self::open_turn(&Chat::messages(conn, id, 0)).map(|n| {
                let first = Chat::messages(conn, id, n - 1)
                    .first()
                    .and_then(|message| message["fields"][CUT].as_str().map(String::from));
                (n, first)
            });
            (why, turn)
        })?;
        let chat = self.chat.clone();
        let again = lane.write(move |conn| Self::cut_write(conn, &chat, &why, turn, now))??;
        if !again {
            return Ok(());
        }
        let launched = self.launch(lane, false, "");
        launched.map(|_| ()).or_else(|why| {
            self.did_not_start(lane, &why, now);
            let id = self.chat.id.clone();
            lane.write(move |conn| Chat::set(conn, &id, None, "stopped", ""))??;
            Err(why)
        })
    }

    fn cut_write(
        conn: &mut Db,
        chat: &Chat,
        why: &str,
        turn: Option<(i64, Option<String>)>,
        now: i64,
    ) -> Result<bool, Error> {
        if !Self::pinned(conn, chat) {
            return Ok(false);
        }
        let id = &chat.id;
        let Some((n, first)) = turn else {
            Self::end(conn, chat, why, now)?;
            return Ok(false);
        };
        Self::stopped(conn, chat)?;
        if let Some(first) = first {
            let line = format!(
                "Its session ended again: {why}. The first time: {first}. Your next message starts it again."
            );
            Chat::status(conn, id, &line, now);
            return Ok(false);
        }
        Chat::mark(conn, id, n, CUT, json!(why));
        let line =
            format!("Its session ended: {why}. PR Watch starts it again for your last message.");
        Chat::status(conn, id, &line, now);
        Ok(true)
    }

    pub(crate) fn idle_in(&self, lane: &impl Lane, why: &str, now: i64) -> Result<(), Error> {
        let chat = self.chat.clone();
        let why = why.to_string();
        let ended = lane.write(move |conn| {
            if !Self::pinned(conn, &chat) {
                return Ok(false);
            }
            Self::end(conn, &chat, &why, now).map(|()| true)
        })??;
        if !ended {
            return Ok(());
        }
        match lane.read(|conn| self.unfinished(conn))?? {
            Some(ended) => self.finish_in(lane, &ended),
            None => Ok(()),
        }
    }

    pub fn close(conn: &mut Db, chat: &Chat, now: i64) -> Result<(), Error> {
        if chat.state == ENDED {
            return Ok(());
        }
        Self::end(conn, chat, "closed by you", now)?;
        Ok(Chat::set(conn, &chat.id, None, ENDED, "")?)
    }

    pub fn stop(conn: &mut Db, chat: &Chat, now: i64) -> Result<(), Error> {
        if !Self::end_live(conn, chat)? && chat.state != "started" {
            return Ok(());
        }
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
        Sweep {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
        }
        .run(&Direct::on(conn), now, |_| Some(()));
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
