//! The session watch, once a minute and for free: code reads each live session's beats, writes its progress line every
//! 10 minutes and looks for a sign of trouble (`signs`). On a sign it sends one message (the keep-going one, `keepgoing`);
//! 10 awake minutes later, with the sign still there, a fresh Sonnet session looks (`judge`). The beat is what the
//! session last did: a hook event, a tool call, its own line, a change of its transcript. Time counts awake only.
//! `look` decides, `run` does what it says.

use prw_core::door;
use prw_core::macwait::Macwait;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{clock, keep, log, macwait, uncounted};
use prw_pr::engine::{OWNER_BEAT, PR, SESSION_BEAT};
use prw_usage::units;

use crate::judge::Judge;
use crate::keepgoing::Nudges;
use crate::launch::Launcher;
use crate::now::Transcript;
use crate::owed::Owed;
use crate::record::Record;
use crate::signs::{self, Seen, Sign};
use crate::skillcheck;
use crate::tail::Call;
use crate::watchlog::{Entry, WatchLog};
use crate::{end::End, tell::Tell};

/// How often the watch looks.
const EVERY: i64 = 60;
/// How often a session's progress line is written.
const LOG_EVERY: i64 = 10 * 60;
/// A sign that stays this long, awake, after the message wakes the judge.
const LOOK_AFTER: i64 = 10 * 60;
/// How long an idle session with work open is held for the watch, in awake seconds, whatever the watch did.
const HOLD_LIMIT: i64 = 30 * 60;
/// The calls read for the signs.
const CALLS: usize = 20;
const LAST_RUN: &str = "pulse";
/// The note of a sign told to a session (key: its id): `<began>:<sign>:<when told>:<state>`.
const SIGN: &str = "watchsign";
/// The note of the messages the watch sent a session (key: its id): `<began>:<count>:<when the last went>`.
/// The note of a session started again for an unknown skill (key: its id): `<Claude's id>:<unknown answers then>`.
const SKILL_TRY: &str = "skilltry";
const NUDGES: &str = "watchnudge";

/// Where a sign is: the message was sent, the judge looked, no more looks come.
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

/// A sign told to the session's current start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Told {
    sign: Sign,
    at: i64,
    step: Step,
}

/// What the watch decided for one session or for the app.
#[derive(Debug, PartialEq, Eq)]
pub enum Act {
    /// A progress line for the session's log.
    Log(String, Entry),
    /// The beat of a session that works the PR (its key), for the PR's clock.
    Beat(String, i64),
    /// The beat of one session (its id), for the card's idle clock of its own items.
    SessionBeat(String, i64),
    /// The session shows `Sign`: send it its open items.
    Nudge(Record, Sign, String),
    /// The session shows the sign and a keep-going message of the last minutes was that message: note it, send none.
    Count(Record, Sign, i64),
    /// The sign stayed after the message: wake the judge.
    Look(Record, Sign),
    /// The sign is gone: forget it.
    Clear(Record),
    /// Claude Code answered "Unknown skill" to the session's first skill: end it and start it again, once.
    UnknownSkill(Record, usize),
    /// The judge made its move and is idle: close it.
    CloseJudge(Record),
}

/// The watch's turn: the connection it reads and writes and the state folder.
pub struct Pulse<'a> {
    conn: &'a mut Connection,
    state_dir: &'a StateDir,
}

impl<'a> Pulse<'a> {
    pub fn new(conn: &'a mut Connection, state_dir: &'a StateDir) -> Self {
        Pulse { conn, state_dir }
    }

    fn told(conn: &Connection, session: &Record) -> Option<Told> {
        let kept = keep::Keep::on(conn)
            .note_get(SIGN, &session.id)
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
        let kept = format!(
            "{}:{}:{}:{}",
            session.began,
            told.sign.word(),
            told.at,
            told.step.word()
        );
        let _ = keep::Keep::on(self.conn).note_put(SIGN, &session.id, &kept);
    }

    /// The messages sent to this session's current start: (count, when the last went).
    fn sent(&self, session: &Record) -> (u32, i64) {
        Nudges {
            note: NUDGES,
            key: &session.id,
        }
        .sent(self.conn, session.began)
    }

    /// Whether a prompt or a run holds the session: an approval, Claude Code's question dialog open (an AskUserQuestion
    /// call with no answer), or a run it started in its latest turn that goes on. The turn that ended waits for it.
    fn held(session: &Record, calls: &[Call], transcript: Option<&std::path::PathBuf>) -> bool {
        let asking = calls
            .last()
            .is_some_and(|call| call.what.starts_with("AskUserQuestion") && call.result.is_empty());
        session.event == "approval"
            || asking
            || transcript.is_some_and(|path| {
                Transcript::at(&path.to_string_lossy()).runs_in_background(session.began)
            })
    }

    /// Whether the watch has not yet had its say on an idle session: work is open, you did not stop telling it, nothing
    /// holds it and its sign is not past the look (no message yet, or the look is still due). The callers that end an
    /// idle session wait for it, so the watch decides what an idle session with no result becomes. Not for ever: a watch
    /// that could not send or look (the launcher fails) lets go after `HOLD_LIMIT` idle awake minutes, the old close.
    pub fn holds(conn: &Connection, session: &Record, now: i64) -> bool {
        let logs = units::all_logs();
        let transcript = units::log_in(&logs, &session.claude);
        let calls =
            transcript.map_or_else(Vec::new, |path| Call::calls(path, CALLS, session.began));
        session.state == "idle"
            && uncounted::awake(session.event_at, now) < HOLD_LIMIT
            && Owed::of(session).items(conn).is_some()
            && !Tell::of(&session.id, &session.pr).stopped(conn)
            && !Pulse::held(session, &calls, transcript)
            && Pulse::told(conn, session).is_none_or(|told| told.step == Step::Told)
    }

    /// What the watch does now, for the live sessions at `now`.
    pub fn look(&self, now: i64) -> Vec<Act> {
        let live = Record::live(self.conn).unwrap_or_default();
        let logs = units::all_logs();
        let marks = Macwait::new(self.state_dir).live();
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
        // every Working session silent at once is the Mac or the network: the watch only waits
        let seen_at = |session: &Record| {
            let transcript = units::log_in(&logs, &session.claude);
            uncounted::awake(Pulse::beat(session, Pulse::changed(transcript)), now)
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
            let transcript = units::log_in(&logs, &session.claude);
            let latest = Pulse::beat(session, Pulse::changed(transcript));
            let silent = uncounted::awake(latest, now);
            let calls =
                transcript.map_or_else(Vec::new, |path| Call::calls(path, CALLS, session.began));
            let items = Owed::of(session).items(self.conn);
            let seen = Seen {
                session,
                silent,
                idle: uncounted::awake(session.event_at, now),
                held: Pulse::held(session, &calls, transcript),
                open: items.is_some(),
                over_for: Owed::over_for(self.conn, session, now),
                calls: &calls,
            };
            let own = keep::Keep::on(self.conn)
                .note_get(SESSION_BEAT, &session.id)
                .ok()
                .flatten()
                .and_then(|text| text.parse::<i64>().ok());
            if own.is_none_or(|own| latest > own) {
                acts.push(Act::SessionBeat(session.id.clone(), latest));
            }
            if !session.pr.is_empty() && !matches!(session.kind, Kind::Review | Kind::Chat) {
                let kept = keep::Keep::on(self.conn)
                    .note_get(OWNER_BEAT, &session.pr)
                    .ok()
                    .flatten()
                    .and_then(|text| text.parse::<i64>().ok());
                if kept.is_none_or(|kept| latest > kept) {
                    acts.push(Act::Beat(session.pr.clone(), latest));
                }
            }
            if now - WatchLog::read(self.conn, &session.id).last_at() >= LOG_EVERY {
                let entry = Entry::of_session(self.conn, session, silent, now, "");
                acts.push(Act::Log(session.id.clone(), entry));
            }
            let refused = skillcheck::refused_in(&calls);
            if refused > 0 && skillcheck::first_of(session.kind).is_some() {
                let tried = Pulse::skill_tried(self.conn, session);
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
            acts.extend(self.decide(session, sign, items, now));
        }
        acts
    }

    /// What a session's sign asks: nothing, a message, a count of the message just sent, or the judge. One look a sign: a
    /// sign that stays after it is left to the session's own limits.
    fn decide(
        &self,
        session: &Record,
        sign: Option<Sign>,
        items: Option<String>,
        now: i64,
    ) -> Option<Act> {
        let told = Pulse::told(self.conn, session);
        let Some(sign) = sign else {
            return told.map(|_| Act::Clear(session.clone()));
        };
        match told {
            Some(told) if told.sign == sign => {
                let due = told.step == Step::Told && uncounted::awake(told.at, now) >= LOOK_AFTER;
                due.then(|| Act::Look(session.clone(), sign))
            }
            _ => {
                let (count, sent) = self.sent(session);
                // a message of the last minutes was the message; the watch's own third is not sent, the look comes
                // 10 minutes on as after one
                if sent > 0 && now - sent < LOOK_AFTER {
                    return Some(Act::Count(session.clone(), sign, sent));
                }
                if count >= crate::keepgoing::LIMIT {
                    return Some(Act::Count(session.clone(), sign, now));
                }
                if session.kind != Kind::Watch
                    && Tell::of(&session.id, &session.pr).stopped(self.conn)
                {
                    return None;
                }
                let items = items.unwrap_or_else(|| "the work you were asked for".into());
                Some(Act::Nudge(session.clone(), sign, items))
            }
        }
    }

    fn do_act(&mut self, act: Act, now: i64) {
        match act {
            Act::Log(id, entry) => entry.keep(self.conn, &id),
            Act::Beat(pr, at) => {
                // two sessions on one PR each compare with the old note: the later beat stays
                let kept = keep::Keep::on(self.conn)
                    .note_get(OWNER_BEAT, &pr)
                    .ok()
                    .flatten()
                    .and_then(|text| text.parse::<i64>().ok())
                    .unwrap_or(0);
                let _ =
                    keep::Keep::on(self.conn).note_put(OWNER_BEAT, &pr, &at.max(kept).to_string());
            }
            Act::SessionBeat(id, at) => {
                let _ = keep::Keep::on(self.conn).note_put(SESSION_BEAT, &id, &at.to_string());
            }
            Act::Clear(session) => {
                let _ = keep::Keep::on(self.conn).note_del(SIGN, &session.id);
            }
            Act::Count(session, sign, at) => self.put_told(
                &session,
                Told {
                    sign,
                    at,
                    step: Step::Told,
                },
            ),
            Act::Nudge(session, sign, items) => {
                match Tell::send(self.state_dir, &session, &Pulse::message(sign, &items)) {
                    Ok(()) => {
                        let why = format!("told: {}", sign.says());
                        log::action(&format!("{}: {why}", session.id));
                        Entry::of_session(self.conn, &session, 0, now, &why)
                            .keep(self.conn, &session.id);
                        let (count, _) = self.sent(&session);
                        let sent = format!("{}:{}:{now}", session.began, count + 1);
                        let _ = keep::Keep::on(self.conn).note_put(NUDGES, &session.id, &sent);
                        let told = Told {
                            sign,
                            at: now,
                            step: Step::Told,
                        };
                        self.put_told(&session, told);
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
                let _ = End::of(self.state_dir).close(self.conn, &session);
            }
        }
    }

    /// How many unknown-skill answers the session's transcript held when it was started again for them; none when it
    /// was not, in this conversation.
    fn skill_tried(conn: &Connection, session: &Record) -> Option<usize> {
        let note = keep::Keep::on(conn)
            .note_get(SKILL_TRY, &session.id)
            .ok()
            .flatten()?;
        let (claude, count) = note.split_once(':')?;
        (claude == session.claude).then(|| count.parse().unwrap_or(0))
    }

    /// The first skill did not load: the session ends and starts again once (a new process reads the plugin folder
    /// afresh); the second time the PR is parked with the reason, and the session stays ended.
    fn unknown_skill(&mut self, session: &Record, refused: usize) {
        let Some(skill) = skillcheck::first_of(session.kind) else {
            return;
        };
        let name = prw_guard::KindWords::skill_name(skill);
        let again = Pulse::skill_tried(self.conn, session).is_some();
        let _ = End::of(self.state_dir).close(self.conn, session);
        if again {
            let line = format!("unknown skill {name}, started again and still unknown");
            log::action(&format!("{}: {line}", session.id));
            skillcheck::Plugin::of(self.state_dir).report(
                session,
                &name,
                "started again and still unknown",
            );
            if !session.pr.is_empty() {
                let _ = door::ParkedLine {
                    tbl: PR,
                    key: &session.pr,
                    line: &line,
                }
                .park(self.conn);
            }
            return;
        }
        let _ = keep::Keep::on(self.conn).note_put(
            SKILL_TRY,
            &session.id,
            &format!("{}:{refused}", session.claude),
        );
        log::action(&format!(
            "{}: unknown skill {name}, started again",
            session.id
        ));
        let hear = format!("Use the {name} skill.");
        if let Err(why) = Launcher::of(self.state_dir).resume_with(&session.id, &hear) {
            log::action(&format!("{}: starting again broke: {why}", session.id));
        }
    }

    /// The watch's turn, at most once a minute: what `look` says is done.
    pub fn run(&mut self) {
        let now = clock::now();
        let last = keep::Keep::on(self.conn)
            .note_get(LAST_RUN, "all")
            .ok()
            .flatten()
            .and_then(|text| text.parse::<i64>().ok())
            .unwrap_or(0);
        if now - last < EVERY {
            return;
        }
        let _ = keep::Keep::on(self.conn).note_put(LAST_RUN, "all", &now.to_string());
        // a sleep since the last look counts from here, whoever's tick comes first
        uncounted::tick();
        for act in self.look(now) {
            self.do_act(act, now);
        }
    }

    /// The latest change of the transcript file, in seconds; 0 when it is not there.
    fn changed(path: Option<&std::path::PathBuf>) -> i64 {
        path.and_then(|path| std::fs::metadata(path).ok())
            .and_then(|meta| meta.modified().ok())
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
    }

    /// The latest the session showed any sign of life.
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

    /// A mark of a run that waits for the Mac under the session's folder or ticket.
    fn waits_for_the_mac(marks: &[macwait::Mark], session: &Record) -> bool {
        marks.iter().any(|mark| {
            (!session.folder.is_empty() && mark.folder.starts_with(&session.folder))
                || (!session.key.is_empty() && mark.key.as_deref() == Some(session.key.as_str()))
        })
    }

    /// What a sign's message says: the open items, or for a review that is done, that it may stop.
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

#[cfg(test)]
#[path = "tests/pulse.rs"]
mod tests;
