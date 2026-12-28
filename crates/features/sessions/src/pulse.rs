use std::path::PathBuf;

use prw_core::cli::limithit::LimitHit;
use prw_core::cli::log::SessionLog;
use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_pr::engine::{OWNER_BEAT, SESSION_BEAT};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::uncounted;

use crate::keepgoing::Nudges;
use crate::logplace::LogPlace;
use crate::now::Transcript;
use crate::owed::Owed;
use crate::ownstop::OwnStop;
use crate::planstop::PlanStop;
use crate::record::Record;
use crate::sessionfolder::SessionFolder;
use crate::signs::{self, Seen, Sign};
use crate::skillcheck;
use crate::tail::Call;
use crate::tell::Tell;
use crate::unreadrow::UnreadRow;
use crate::waitmarks::WaitMarks;
use crate::watchlog::{Entry, WatchLog};
use crate::Error;

const LOG_EVERY: i64 = 10 * 60;
const LOOK_AFTER: i64 = 10 * 60;
const HOLD_LIMIT: i64 = 30 * 60;
const CALLS: usize = 20;
const SIGN: &str = "watchsign";
const SKILL_TRY: &str = "skilltry";
const NUDGES: &str = "watchnudge";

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
    SubscriptionRefused(Record, String),
}

#[derive(Debug)]
pub struct Look {
    pub acts: Vec<Act>,
    pub unread: Vec<UnreadRow>,
}

pub struct Pulse;

impl Pulse {
    fn told(conn: &Db, session: &Record) -> Result<Option<Told>, Failure> {
        let kept = keep::Keep::on(conn).note_get(SIGN, session.id.as_str())?;
        Ok(kept.and_then(|kept| Pulse::parse_told(&kept, session)))
    }

    fn parse_told(kept: &str, session: &Record) -> Option<Told> {
        let mut parts = kept.split(':');
        let began: i64 = parts.next()?.parse().ok()?;
        let sign = Sign::parse(parts.next()?)?;
        let at = parts.next()?.parse().ok()?;
        let step = Step::parse(parts.next()?)?;
        (began == session.began).then_some(Told { sign, at, step })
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

    fn nudges(session: &Record) -> Nudges<'_> {
        Nudges {
            note: NUDGES,
            key: session.id.as_str(),
        }
    }

    fn sent(conn: &Db, session: &Record) -> (u32, i64) {
        Self::nudges(session).sent(conn, session.began)
    }

    fn asks(conn: &Db, id: &str) -> Result<bool, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(crate::event::ASKING, id)?
            .is_some())
    }

    fn is_asking(conn: &Db, id: &str) -> bool {
        Self::asks(conn, id).unwrap_or(false)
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

    fn plan_stop(session: &Record, transcript: Option<&PathBuf>) -> Option<PlanStop> {
        let waits_it_out = session.state == "idle" && session.kind.waits_for_plan();
        transcript
            .filter(|_| waits_it_out)
            .and_then(|path| PlanStop::in_log(&SessionLog::at(session.cli, path), session))
            .filter(|stop| !stop.is_fable_only())
    }

    pub fn holds(conn: &Db, state_dir: &StateDir, session: &Record, now: i64) -> bool {
        let transcript = LogPlace::of(&[session], now).path(session);
        Self::moves(session, transcript.as_ref(), now)
            || WaitMarks::live(state_dir).holds(session)
            || OwnStop::of(conn, session.id.as_str()).is_held()
            || (session.state == "idle"
                && Owed::of(session).items(conn).is_some()
                && !Pulse::is_asking(conn, session.id.as_str())
                && Self::may_go_on(conn, session, transcript.as_ref(), now)
                && !Self::is_stopped(conn, session))
    }

    fn is_stopped(conn: &Db, session: &Record) -> bool {
        Tell::of(session.id.as_str(), &session.pr)
            .stopped(conn)
            .unwrap_or_else(|why| {
                log::action(&format!(
                    "{}: stays open: its notes could not be read: {why}",
                    session.id
                ));
                false
            })
    }

    fn may_go_on(conn: &Db, session: &Record, transcript: Option<&PathBuf>, now: i64) -> bool {
        if let Some(stop) = Self::plan_stop(session, transcript) {
            return uncounted::awake(session.event_at.max(stop.reset.at()), now) < HOLD_LIMIT;
        }
        let calls = Self::calls(session, transcript);
        uncounted::awake(session.event_at, now) < HOLD_LIMIT
            && !Pulse::held(session, &calls, transcript)
            && match Pulse::told(conn, session) {
                Ok(told) => told.is_none_or(|told| told.step == Step::Told),
                Err(_) => true,
            }
    }

    fn calls(session: &Record, transcript: Option<&PathBuf>) -> Vec<Call> {
        transcript.map_or_else(Vec::new, |path| {
            Call::calls_for(session.cli, path, CALLS, session.began)
        })
    }

    fn moves(session: &Record, transcript: Option<&PathBuf>, now: i64) -> bool {
        let changed = Self::changed(transcript);
        session.state == "starting"
            && !session.waits_for_task()
            && changed > session.began
            && uncounted::awake(changed, now) < signs::SILENT
    }

    pub fn look_on(conn: &Db, state_dir: &StateDir, now: i64) -> Result<Look, Error> {
        SessionFolder::sweep(state_dir, conn);
        let (live, unread) = UnreadRow::apart(Record::live_rows(conn)?);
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
        if unread.is_empty() {
            LogPlace::keep_only(&watched);
        }
        let marks = if watched.is_empty() {
            WaitMarks::default()
        } else {
            WaitMarks::live(state_dir)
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
        let shelf = prw_pr::pictureshelf::PictureShelf::new();
        for session in watched {
            let transcript = places.path(session);
            let latest = Pulse::beat(session, Pulse::changed(transcript.as_ref()));
            let silent = uncounted::awake(latest, now);
            let calls = Self::calls(session, transcript.as_ref());
            let items = Owed::of(session).items_on(conn, &shelf);
            let open_work_log = transcript.as_ref().filter(|_| items.is_some());
            let plan_stop = Self::plan_stop(session, open_work_log);
            let stop = plan_stop.as_ref();
            let asks = Pulse::asks(conn, session.id.as_str());
            let seen = Seen {
                session,
                silent,
                idle: uncounted::awake(session.event_at, now),
                held: asks.as_ref().is_ok_and(|asks| *asks)
                    || OwnStop::of(conn, session.id.as_str()).is_held()
                    || (stop.is_none() && Pulse::held(session, &calls, transcript.as_ref())),
                open: items.is_some(),
                over_for: Owed::over_for(conn, session, now),
                calls: &calls,
            };
            let own = Pulse::kept_beat(conn, SESSION_BEAT, session.id.as_str());
            if own.is_none_or(|own| latest > own) {
                acts.push(Act::SessionBeat(session.id.to_string(), latest));
            }
            if !session.pr.is_empty() && !matches!(session.kind, Kind::Review | Kind::Chat) {
                let kept = Pulse::kept_beat(conn, OWNER_BEAT, &session.pr);
                if kept.is_none_or(|kept| latest > kept) {
                    acts.push(Act::Beat(session.pr.clone(), latest));
                }
            }
            if now - WatchLog::read(conn, session.id.as_str()).last_at() >= LOG_EVERY {
                let entry = Entry::of_session(conn, session, silent, now, "");
                acts.push(Act::Log(session.id.to_string(), entry));
            }
            if Self::push_early_act(conn, session, transcript.as_ref(), &calls, &mut acts) {
                continue;
            }
            let skip = Self::expected(&marks, session, all_silent);
            let waits = matches!(session.state.as_str(), "starting" | "waits_for_approval")
                || stop.is_some_and(|stop| stop.runs(now));
            let sign = if waits { None } else { seen.sign(skip) };
            match asks {
                Ok(_) => acts.extend(Self::decide(conn, session, sign, items, stop, now)),
                Err(why) => Self::say_unread(session, sign, &why),
            }
        }
        Ok(Look { acts, unread })
    }

    fn push_early_act(
        conn: &Db,
        session: &Record,
        transcript: Option<&PathBuf>,
        calls: &[Call],
        acts: &mut Vec<Act>,
    ) -> bool {
        let refusal = transcript
            .filter(|_| PlanStop::reaps_refusal(session.kind))
            .and_then(|path| LimitHit::refusal_in(&SessionLog::at(session.cli, path)));
        if let Some(refusal) = refusal {
            acts.push(Act::SubscriptionRefused(session.clone(), refusal));
            return true;
        }
        let refused = if session.cli.has_skill_tool() {
            skillcheck::refused_in(calls)
        } else {
            0
        };
        if refused > 0 && skillcheck::first_of(session.kind).is_some() {
            let tried = Pulse::skill_tried(conn, session);
            if tried.is_none_or(|tried| refused > tried) {
                acts.push(Act::UnknownSkill(session.clone(), refused));
            }
            return true;
        }
        false
    }

    fn decide(
        conn: &Db,
        session: &Record,
        sign: Option<Sign>,
        items: Option<String>,
        plan_stop: Option<&PlanStop>,
        now: i64,
    ) -> Option<Act> {
        Self::decided(conn, session, sign, items, plan_stop, now).unwrap_or_else(|why| {
            Self::say_unread(session, sign, &why);
            None
        })
    }

    fn kept_beat(conn: &Db, note: &str, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(note, key)
            .ok()
            .flatten()
            .and_then(|text| text.parse().ok())
    }

    fn say_unread(session: &Record, sign: Option<Sign>, why: &Failure) {
        if sign.is_some() {
            log::action(&format!(
                "{}: no nudge: its notes could not be read: {why}",
                session.id
            ));
        }
    }

    fn decided(
        conn: &Db,
        session: &Record,
        sign: Option<Sign>,
        items: Option<String>,
        plan_stop: Option<&PlanStop>,
        now: i64,
    ) -> Result<Option<Act>, Failure> {
        let told = Pulse::told(conn, session)?;
        let Some(sign) = sign else {
            return Ok(told.map(|_| Act::Clear(session.clone())));
        };
        let counts = |at: i64| plan_stop.is_none_or(|stop| !stop.forgives(at));
        match told.filter(|told| counts(told.at)) {
            Some(told) if told.sign == sign => {
                let due = told.step == Step::Told && uncounted::awake(told.at, now) >= LOOK_AFTER;
                Ok(due.then(|| Act::Look(session.clone(), sign)))
            }
            _ => {
                let (count, sent) = Some(Self::nudges(session).sent_checked(conn, session.began)?)
                    .filter(|(_, sent)| counts(*sent))
                    .unwrap_or_default();
                if sent > 0 && now - sent < LOOK_AFTER {
                    return Ok(Some(Act::Count(session.clone(), sign, sent)));
                }
                if count >= crate::keepgoing::LIMIT {
                    return Ok(Some(Act::Count(session.clone(), sign, now)));
                }
                if session.kind != Kind::Watch
                    && Tell::of(session.id.as_str(), &session.pr).stopped(conn)?
                {
                    return Ok(None);
                }
                let items = items.unwrap_or_else(|| "the work you were asked for".into());
                Ok(Some(Act::Nudge(session.clone(), sign, items)))
            }
        }
    }

    pub fn beat_owner(conn: &Db, pr: &str, at: i64) -> Result<(), Failure> {
        let kept = keep::Keep::on(conn)
            .note_get(OWNER_BEAT, pr)?
            .and_then(|text| text.parse::<i64>().ok())
            .unwrap_or(0);
        keep::Keep::on(conn).note_put(OWNER_BEAT, pr, &at.max(kept).to_string())
    }

    fn apply_db(conn: &mut Db, act: Act) {
        match act {
            Act::Log(id, entry) => entry.keep(conn, &id),
            Act::Beat(pr, at) => {
                Self::beat_owner(conn, &pr, at).or_log("owner beat note");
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
            Act::Nudge(..)
            | Act::Look(..)
            | Act::UnknownSkill(..)
            | Act::CloseJudge(..)
            | Act::SubscriptionRefused(..) => {}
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
            | Act::CloseJudge(..)
            | Act::SubscriptionRefused(..) => true,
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

    fn changed(path: Option<&std::path::PathBuf>) -> i64 {
        path.and_then(|path| std::fs::metadata(path).ok())
            .and_then(|meta| meta.modified().ok())
            .map_or(0, clock::secs)
    }

    fn beat(session: &Record, transcript: i64) -> i64 {
        session.beat().max(transcript)
    }

    fn expected(marks: &WaitMarks, session: &Record, all_silent: bool) -> &'static [Sign] {
        if marks.holds(session) {
            &[Sign::Silent, Sign::IdleOpen]
        } else if all_silent {
            &[Sign::Silent]
        } else {
            &[]
        }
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

mod lastlook;
mod tick;
pub use lastlook::LastLook;
pub use tick::Reach;

#[cfg(test)]
#[path = "tests/pulse.rs"]
mod tests;
