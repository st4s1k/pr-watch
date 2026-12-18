use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};

use prw_core::cli::provider::Provider;
use prw_core::macwait::Macwait;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_core::{
    log::{self, OrLog},
    macwait,
};
use prw_pr::engine::{OWNER_BEAT, PR, SESSION_BEAT};
use prw_store::door;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{clock, uncounted};

use crate::end::End;
use crate::judge::Judge;
use crate::keepgoing::Nudges;
use crate::launch::Launcher;
use crate::logplace::LogPlace;
use crate::now::Transcript;
use crate::owed::Owed;
use crate::ownstop::OwnStop;
use crate::record::Record;
use crate::sender::{Sender, Sent};
use crate::sessionfolder::SessionFolder;
use crate::signs::{self, Seen, Sign};
use crate::skillcheck;
use crate::tail::Call;
use crate::tell::Tell;
use crate::watchlog::{Entry, WatchLog};

const EVERY: i64 = 60;
const LOG_EVERY: i64 = 10 * 60;
const LOOK_AFTER: i64 = 10 * 60;
const HOLD_LIMIT: i64 = 30 * 60;
const CALLS: usize = 20;
const SIGN: &str = "watchsign";
const SKILL_TRY: &str = "skilltry";
const NUDGES: &str = "watchnudge";
static LAST_RUN: AtomicI64 = AtomicI64::new(i64::MIN);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Told,
    Looked,
    GivenUp,
}

impl Step {
    fn word(self) -> &'static str {
        match self {
            Step::Told => "told",
            Step::Looked => "looked",
            Step::GivenUp => "given-up",
        }
    }

    fn parse(word: &str) -> Option<Step> {
        [Step::Told, Step::Looked, Step::GivenUp]
            .into_iter()
            .find(|step| step.word() == word)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Told {
    sign: Sign,
    at: i64,
    step: Step,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Act {
    Log(String, Entry),
    Beat(String, i64),
    SessionBeat(String, i64),
    Nudge(Record, Sign, String),
    Count(Record, Sign, i64),
    Look(Record, Sign),
    Clear(Record),
    UnknownSkill(Record, usize),
    CloseJudge(Record),
}

pub struct Pulse<'a> {
    conn: &'a mut Db,
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    jira: Option<&'a dyn TicketBoard>,
}

impl<'a> Pulse<'a> {
    pub fn new(
        conn: &'a mut Db,
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Self {
        Pulse {
            conn,
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            jira,
        }
    }

    fn end(&self) -> End<'a> {
        End::of(self.state_dir, self.sessions, self.programs)
    }

    fn told(conn: &Db, session: &Record) -> Option<Told> {
        let kept = keep::Keep::on(conn)
            .note_get(SIGN, session.id.as_str())
            .ok()
            .flatten()?;
        let mut parts = kept.split(':');
        let began: i64 = parts.next()?.parse().ok()?;
        let sign = Sign::parse(parts.next()?)?;
        let at = parts.next()?.parse().ok()?;
        let step = Step::parse(parts.next()?)?;
        (began == session.began).then_some(Told { sign, at, step })
    }

    fn put_told(&mut self, session: &Record, told: Told) {
        Self::put_told_on(self.conn, session, told);
    }

    fn put_told_on(conn: &Db, session: &Record, told: Told) {
        let kept = format!(
            "{}:{}:{}:{}",
            session.began,
            told.sign.word(),
            told.at,
            told.step.word()
        );
        keep::Keep::on(conn)
            .note_put(SIGN, session.id.as_str(), &kept)
            .or_log("pulse sign note");
    }

    fn sent(conn: &Db, session: &Record) -> (u32, i64) {
        Nudges {
            note: NUDGES,
            key: session.id.as_str(),
        }
        .sent(conn, session.began)
    }

    fn is_asking(conn: &Db, id: &str) -> bool {
        keep::Keep::on(conn)
            .note_get(crate::event::ASKING, id)
            .ok()
            .flatten()
            .is_some()
    }

    fn held(session: &Record, calls: &[Call], transcript: Option<&PathBuf>) -> bool {
        let asking = calls.last().is_some_and(|call| {
            (call.what.starts_with("AskUserQuestion") || call.what.starts_with("ask_question"))
                && call.result.is_empty()
        });
        session.event == "approval"
            || asking
            || transcript.is_some_and(|path| {
                Transcript::for_cli(session.cli, &path.to_string_lossy())
                    .runs_in_background(session.began)
            })
    }

    pub fn holds(conn: &Db, session: &Record, now: i64) -> bool {
        let transcript = LogPlace::of(&[session], now).path(session);
        let calls = transcript.as_deref().map_or_else(Vec::new, |path| {
            Call::calls_for(session.cli, path, CALLS, session.began)
        });
        Self::moves(session, transcript.as_ref(), now)
            || OwnStop::of(conn, session.id.as_str()).is_held()
            || (session.state == "idle"
                && uncounted::awake(session.event_at, now) < HOLD_LIMIT
                && Owed::of(session).items(conn).is_some()
                && !Tell::of(session.id.as_str(), &session.pr).stopped(conn)
                && !Pulse::is_asking(conn, session.id.as_str())
                && !Pulse::held(session, &calls, transcript.as_ref())
                && Pulse::told(conn, session).is_none_or(|told| told.step == Step::Told))
    }

    fn moves(session: &Record, transcript: Option<&PathBuf>, now: i64) -> bool {
        let changed = Self::changed(transcript);
        session.state == "starting"
            && !session.waits_for_task()
            && changed > session.began
            && uncounted::awake(changed, now) < signs::SILENT
    }

    pub fn look(&self, now: i64) -> Vec<Act> {
        Self::look_on(self.conn, self.state_dir, now)
    }

    pub fn look_on(conn: &Db, state_dir: &StateDir, now: i64) -> Vec<Act> {
        SessionFolder::sweep(state_dir, conn);
        let live = Record::live(conn).unwrap_or_default();
        let mut acts = Vec::new();
        let watched: Vec<&Record> = live
            .iter()
            .filter(|session| {
                if session.kind == Kind::Watch && session.state == "idle" {
                    acts.push(Act::CloseJudge((*session).clone()));
                }
                !matches!(session.kind, Kind::Watch | Kind::Mine)
            })
            .collect();
        let places = LogPlace::of(&watched, now);
        LogPlace::keep_only(&watched);
        let marks = if watched.is_empty() {
            Vec::new()
        } else {
            Macwait::new(state_dir).live()
        };
        let seen_at = |session: &Record| {
            let transcript = places.path(session);
            uncounted::awake(
                Pulse::beat(session, Pulse::changed(transcript.as_ref())),
                now,
            )
        };
        let working: Vec<&&Record> = watched
            .iter()
            .filter(|session| session.state == "working")
            .collect();
        let all_silent = working.len() >= 2
            && working
                .iter()
                .all(|session| seen_at(session) > signs::SILENT);
        for session in watched {
            let transcript = places.path(session);
            let latest = Pulse::beat(session, Pulse::changed(transcript.as_ref()));
            let silent = uncounted::awake(latest, now);
            let calls = transcript.as_deref().map_or_else(Vec::new, |path| {
                Call::calls_for(session.cli, path, CALLS, session.began)
            });
            let items = Owed::of(session).items(conn);
            let seen = Seen {
                session,
                silent,
                idle: uncounted::awake(session.event_at, now),
                held: Pulse::is_asking(conn, session.id.as_str())
                    || OwnStop::of(conn, session.id.as_str()).is_held()
                    || Pulse::held(session, &calls, transcript.as_ref()),
                open: items.is_some(),
                over_for: Owed::over_for(conn, session, now),
                calls: &calls,
            };
            let own = keep::Keep::on(conn)
                .note_get(SESSION_BEAT, session.id.as_str())
                .ok()
                .flatten()
                .and_then(|text| text.parse::<i64>().ok());
            if own.is_none_or(|own| latest > own) {
                acts.push(Act::SessionBeat(session.id.to_string(), latest));
            }
            if !session.pr.is_empty() && !matches!(session.kind, Kind::Review | Kind::Chat) {
                let kept = keep::Keep::on(conn)
                    .note_get(OWNER_BEAT, &session.pr)
                    .ok()
                    .flatten()
                    .and_then(|text| text.parse::<i64>().ok());
                if kept.is_none_or(|kept| latest > kept) {
                    acts.push(Act::Beat(session.pr.clone(), latest));
                }
            }
            if now - WatchLog::read(conn, session.id.as_str()).last_at() >= LOG_EVERY {
                let entry = Entry::of_session(conn, session, silent, now, "");
                acts.push(Act::Log(session.id.to_string(), entry));
            }
            let refused = if session.cli.has_skill_tool() {
                skillcheck::refused_in(&calls)
            } else {
                0
            };
            if refused > 0 && skillcheck::first_of(session.kind).is_some() {
                let tried = Pulse::skill_tried(conn, session);
                if tried.is_none_or(|tried| refused > tried) {
                    acts.push(Act::UnknownSkill(session.clone(), refused));
                }
                continue;
            }
            let skip: &[Sign] = if all_silent || Pulse::waits_for_the_mac(&marks, session) {
                &[Sign::Silent]
            } else {
                &[]
            };
            let waits_on_you = matches!(session.state.as_str(), "starting" | "waits_for_approval");
            let sign = if waits_on_you { None } else { seen.sign(skip) };
            acts.extend(Self::decide(conn, session, sign, items, now));
        }
        acts
    }

    fn decide(
        conn: &Db,
        session: &Record,
        sign: Option<Sign>,
        items: Option<String>,
        now: i64,
    ) -> Option<Act> {
        let told = Pulse::told(conn, session);
        let Some(sign) = sign else {
            return told.map(|_| Act::Clear(session.clone()));
        };
        match told {
            Some(told) if told.sign == sign => {
                let due = told.step == Step::Told && uncounted::awake(told.at, now) >= LOOK_AFTER;
                due.then(|| Act::Look(session.clone(), sign))
            }
            _ => {
                let (count, sent) = Self::sent(conn, session);
                if sent > 0 && now - sent < LOOK_AFTER {
                    return Some(Act::Count(session.clone(), sign, sent));
                }
                if count >= crate::keepgoing::LIMIT {
                    return Some(Act::Count(session.clone(), sign, now));
                }
                if session.kind != Kind::Watch
                    && Tell::of(session.id.as_str(), &session.pr).stopped(conn)
                {
                    return None;
                }
                let items = items.unwrap_or_else(|| "the work you were asked for".into());
                Some(Act::Nudge(session.clone(), sign, items))
            }
        }
    }

    fn apply_db(conn: &mut Db, act: Act) {
        match act {
            Act::Log(id, entry) => entry.keep(conn, &id),
            Act::Beat(pr, at) => {
                let kept = keep::Keep::on(conn)
                    .note_get(OWNER_BEAT, &pr)
                    .ok()
                    .flatten()
                    .and_then(|text| text.parse::<i64>().ok())
                    .unwrap_or(0);
                keep::Keep::on(conn)
                    .note_put(OWNER_BEAT, &pr, &at.max(kept).to_string())
                    .or_log("owner beat note");
            }
            Act::SessionBeat(id, at) => {
                keep::Keep::on(conn)
                    .note_put(SESSION_BEAT, &id, &at.to_string())
                    .or_log("session beat note");
            }
            Act::Clear(session) => {
                keep::Keep::on(conn)
                    .note_del(SIGN, session.id.as_str())
                    .or_log("pulse sign note");
            }
            Act::Count(session, sign, at) => Self::put_told_on(
                conn,
                &session,
                Told {
                    sign,
                    at,
                    step: Step::Told,
                },
            ),
            Act::Nudge(..) | Act::Look(..) | Act::UnknownSkill(..) | Act::CloseJudge(..) => {}
        }
    }

    fn is_db_only(act: &Act) -> bool {
        matches!(
            act,
            Act::Log(..) | Act::Beat(..) | Act::SessionBeat(..) | Act::Clear(..) | Act::Count(..)
        )
    }

    fn is_current(conn: &Db, act: &Act) -> bool {
        match act {
            Act::Clear(session) | Act::Count(session, ..) => session.is_still(conn),
            Act::Log(..)
            | Act::Beat(..)
            | Act::SessionBeat(..)
            | Act::Nudge(..)
            | Act::Look(..)
            | Act::UnknownSkill(..)
            | Act::CloseJudge(..) => true,
        }
    }

    fn keep_nudge(conn: &mut Db, session: &Record, sign: Sign, now: i64) {
        let why = format!("told: {}", sign.says());
        Entry::of_session(conn, session, 0, now, &why).keep(conn, session.id.as_str());
        let (count, _) = Self::sent(conn, session);
        let sent = format!("{}:{}:{now}", session.began, count + 1);
        keep::Keep::on(conn)
            .note_put(NUDGES, session.id.as_str(), &sent)
            .or_log("nudges note");
        let told = Told {
            sign,
            at: now,
            step: Step::Told,
        };
        Self::put_told_on(conn, session, told);
    }

    fn do_act(&mut self, act: Act, now: i64) {
        match act {
            act @ (Act::Log(..)
            | Act::Beat(..)
            | Act::SessionBeat(..)
            | Act::Clear(..)
            | Act::Count(..)) => Self::apply_db(self.conn, act),
            Act::Nudge(session, sign, items) => {
                match Sender::new(self.state_dir, self.sessions)
                    .send(&session, &Pulse::message(sign, &items))
                {
                    Ok(Sent::NotNow(_)) => {}
                    Ok(Sent::Typed) => {
                        log::action(&format!("{}: told: {}", session.id, sign.says()));
                        Self::keep_nudge(self.conn, &session, sign, now);
                    }
                    Err(why) => log::action(&format!(
                        "{}: the message to its {} session broke: {why}",
                        session.id,
                        sign.word()
                    )),
                }
            }
            Act::Look(session, sign) => {
                let mut judge = Judge {
                    state_dir: self.state_dir,
                    sessions: self.sessions,
                    programs: self.programs,
                    claude: self.claude,
                    notifier: self.notifier,
                    jira: self.jira,
                    conn: self.conn,
                };
                let step = match judge.wake(&session, sign, now) {
                    Ok(true) => Step::Looked,
                    Ok(false) => Step::GivenUp,
                    Err(why) => {
                        log::action(&format!("{}: the look at it broke: {why}", session.id));
                        return;
                    }
                };
                let told = Told {
                    sign,
                    at: now,
                    step,
                };
                self.put_told(&session, told);
            }
            Act::UnknownSkill(session, refused) => self.unknown_skill(&session, refused),
            Act::CloseJudge(session) => {
                self.end()
                    .close(self.conn, &session)
                    .or_log("close judge session");
            }
        }
    }

    fn skill_tried(conn: &Db, session: &Record) -> Option<usize> {
        let note = keep::Keep::on(conn)
            .note_get(SKILL_TRY, session.id.as_str())
            .ok()
            .flatten()?;
        let (claude, count) = note.split_once(':')?;
        session
            .conversation
            .as_ref()
            .is_some_and(|id| id.as_str() == claude)
            .then(|| count.parse().unwrap_or(0))
    }

    fn unknown_skill(&mut self, session: &Record, refused: usize) {
        let Some(skill) = skillcheck::first_of(session.kind) else {
            return;
        };
        let name = prw_guard::KindWords::skill_name(skill, session.cli);
        let again = Pulse::skill_tried(self.conn, session).is_some();
        self.end()
            .close(self.conn, session)
            .or_log("close unknown-skill session");
        if again {
            let line = format!("unknown skill {name}, started again and still unknown");
            log::action(&format!("{}: {line}", session.id));
            skillcheck::Plugin::of(self.state_dir).report(
                session,
                &name,
                "started again and still unknown",
            );
            if !session.pr.is_empty() {
                door::ParkedLine {
                    tbl: PR,
                    key: &session.pr,
                    line: &line,
                }
                .park(self.conn)
                .or_log("park unknown skill");
            }
            return;
        }
        keep::Keep::on(self.conn)
            .note_put(
                SKILL_TRY,
                session.id.as_str(),
                &format!(
                    "{}:{refused}",
                    session
                        .conversation
                        .as_ref()
                        .map_or("", prw_types::ConversationId::as_str)
                ),
            )
            .or_log("skill try note");
        log::action(&format!(
            "{}: unknown skill {name}, started again",
            session.id
        ));
        let hear = format!("Use the {name} skill.");
        if let Err(why) = Launcher::resume_only(
            self.state_dir,
            self.sessions,
            self.programs,
            &session.id,
            &hear,
        ) {
            log::action(&format!("{}: starting again broke: {why}", session.id));
        }
    }

    pub fn run(&mut self) {
        self.run_at(&LAST_RUN, clock::now());
    }

    pub fn run_at(&mut self, last_run: &AtomicI64, now: i64) -> bool {
        let last = last_run.load(Ordering::Relaxed);
        if last != i64::MIN && now.saturating_sub(last) < EVERY {
            return false;
        }
        last_run.store(now, Ordering::Relaxed);
        uncounted::tick();
        for act in self.look(now) {
            self.do_act(act, now);
        }
        true
    }

    fn changed(path: Option<&std::path::PathBuf>) -> i64 {
        path.and_then(|path| std::fs::metadata(path).ok())
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
    }

    fn beat(session: &Record, transcript: i64) -> i64 {
        [
            session.event_at,
            session.tool_at,
            session.line.at,
            session.began,
            transcript,
        ]
        .into_iter()
        .max()
        .unwrap_or_default()
    }

    fn waits_for_the_mac(marks: &[macwait::Mark], session: &Record) -> bool {
        let key = session.key.to_string();
        marks.iter().any(|mark| {
            (!session.folder.is_empty() && mark.folder.starts_with(&session.folder))
                || (!key.is_empty() && mark.key.as_deref() == Some(key.as_str()))
        })
    }

    fn message(sign: Sign, items: &str) -> String {
        match sign {
            Sign::DoneStillRunning => {
                "Your pass is over. Stop here unless you are asked something.".into()
            }
            Sign::Silent
            | Sign::IdleOpen
            | Sign::RefusedThenStopped
            | Sign::RefusalRun
            | Sign::Question
            | Sign::Looping => Nudges::message(items),
        }
    }
}

mod tick;
pub use tick::Reach;

#[cfg(test)]
#[path = "tests/pulse.rs"]
mod tests;
