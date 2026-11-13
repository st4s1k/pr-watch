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
use prw_pr::engine::{OWNER_BEAT, PASS};
use prw_usage::units;

use crate::judge::Judge;
use crate::keepgoing::{self, Nudges};
use crate::owed::Owed;
use crate::record::{self, Record};
use crate::signs::{self, Seen, Sign};
use crate::watchlog::{Entry, WatchLog};
use crate::{end, tail, tell};

/// How often the watch looks.
const EVERY: i64 = 60;
/// How often a session's progress line is written.
const LOG_EVERY: i64 = 10 * 60;
/// A sign that stays this long, awake, after the message wakes the judge.
const LOOK_AFTER: i64 = 10 * 60;
/// The calls read for the signs.
const CALLS: usize = 20;
const LAST_RUN: &str = "pulse";
/// The note of a sign told to a session (key: its id): `<began>:<sign>:<when told>:<state>`.
const SIGN: &str = "watchsign";
/// The note of the messages the watch sent a session (key: its id): `<began>:<count>:<when the last went>`.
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
    /// The session shows `Sign`: send it its open items.
    Nudge(Record, Sign, String),
    /// The session shows the sign and a keep-going message of the last minutes was that message: note it, send none.
    Count(Record, Sign, i64),
    /// The sign stayed after the message: wake the judge.
    Look(Record, Sign),
    /// The sign is gone: forget it.
    Clear(Record),
    /// The judge made its move and is idle: close it.
    CloseJudge(Record),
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
        | Sign::RefusedThenStopped
        | Sign::RefusalRun
        | Sign::Question
        | Sign::Looping => keepgoing::message(items),
    }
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

    fn told_of(&self, session: &Record) -> Option<Told> {
        let kept = keep::note_get(self.conn, SIGN, &session.id)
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
        let _ = keep::note_put(self.conn, SIGN, &session.id, &kept);
    }

    /// What is owed, as the message says it; none when the session owes nothing: its work was reported done, it says it
    /// waits (`prw now --waits`), its ticket's question is asked, its step waits for someone else, or its PR has no item
    /// and no comment left for a fix session.
    fn open_items(&self, session: &Record) -> Option<String> {
        if !session.line.waits.is_empty() || record::done_since(self.conn, session).unwrap_or(false)
        {
            return None;
        }
        match session.kind {
            Kind::Review => {
                let kept = door::read(self.conn, PASS, &session.pr).ok().flatten()?;
                let mine = keep::note_get(self.conn, "pass-session", &session.pr)
                    .ok()
                    .flatten()
                    .is_some_and(|id| id == session.id);
                (mine && kept.state == "running").then(|| "the review's steps and end-pass".into())
            }
            Kind::Plan | Kind::Build => {
                let asked = door::read(self.conn, "question", &session.key)
                    .ok()
                    .flatten()
                    .is_some_and(|kept| kept.state == "asked");
                let step = door::read(self.conn, "step", &session.key).ok().flatten()?;
                keepgoing::ticket_items(&step.state)
                    .filter(|_| !asked)
                    .map(String::from)
            }
            Kind::Fix => Owed::of(&session.pr).by_fix(self.conn),
            Kind::Conflict | Kind::Check => Some("the job PR Watch gave you".into()),
            Kind::Chat | Kind::Watch | Kind::Mine => None,
        }
    }

    /// Awake seconds since a review's pass ended, for a review session whose own pass it was.
    fn over_for(&self, session: &Record, now: i64) -> Option<i64> {
        if session.kind != Kind::Review {
            return None;
        }
        let kept = door::read(self.conn, PASS, &session.pr).ok().flatten()?;
        let mine = keep::note_get(self.conn, "pass-session", &session.pr)
            .ok()
            .flatten()
            .is_some_and(|id| id == session.id);
        (mine && kept.state == "ended").then(|| uncounted::awake(kept.since, now))
    }

    /// When a keep-going message last went to this session's current start.
    fn last_message(&self, session: &Record) -> i64 {
        [("ticketgoon", &session.key), ("reviewgoon", &session.pr)]
            .into_iter()
            .filter(|(_, key)| !key.is_empty())
            .map(|(note, key)| Nudges { note, key }.sent(self.conn, session.began).1)
            .max()
            .unwrap_or(0)
    }

    /// What the watch does now, for the live sessions at `now`.
    pub fn look(&self, now: i64) -> Vec<Act> {
        let live = record::live(self.conn).unwrap_or_default();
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
            uncounted::awake(beat(session, changed(transcript)), now)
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
            let latest = beat(session, changed(transcript));
            let silent = uncounted::awake(latest, now);
            let calls = transcript.map_or_else(Vec::new, |path| tail::calls(path, CALLS));
            let items = self.open_items(session);
            let seen = Seen {
                session,
                silent,
                open: items.is_some(),
                over_for: self.over_for(session, now),
                calls: &calls,
            };
            if !session.pr.is_empty() && session.kind != Kind::Review {
                let kept = keep::note_get(self.conn, OWNER_BEAT, &session.pr)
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
            let skip: &[Sign] = if all_silent || waits_for_the_mac(&marks, session) {
                &[Sign::Silent]
            } else {
                &[]
            };
            let waits_on_you = matches!(session.state.as_str(), "starting" | "waits_for_approval");
            let sign = if waits_on_you {
                None
            } else {
                signs::of(&seen, skip)
            };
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
        let told = self.told_of(session);
        let Some(sign) = sign else {
            return told.map(|_| Act::Clear(session.clone()));
        };
        match told {
            Some(told) if told.sign == sign => {
                let due = told.step == Step::Told && uncounted::awake(told.at, now) >= LOOK_AFTER;
                due.then(|| Act::Look(session.clone(), sign))
            }
            _ => {
                let sent = self.last_message(session);
                let (count, _) = Nudges {
                    note: NUDGES,
                    key: &session.id,
                }
                .sent(self.conn, session.began);
                // a message of the last minutes was the message; the watch's own third is not sent, the look comes
                // 10 minutes on as after one
                if sent > 0 && now - sent < LOOK_AFTER {
                    return Some(Act::Count(session.clone(), sign, sent));
                }
                if count >= keepgoing::LIMIT {
                    return Some(Act::Count(session.clone(), sign, now));
                }
                if session.kind != Kind::Watch && tell::stopped(self.conn, &session.pr, &session.id)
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
                let kept = keep::note_get(self.conn, OWNER_BEAT, &pr)
                    .ok()
                    .flatten()
                    .and_then(|text| text.parse::<i64>().ok())
                    .unwrap_or(0);
                let _ = keep::note_put(self.conn, OWNER_BEAT, &pr, &at.max(kept).to_string());
            }
            Act::Clear(session) => {
                let _ = keep::note_del(self.conn, SIGN, &session.id);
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
                match tell::send(self.state_dir, &session, &message(sign, &items)) {
                    Ok(()) => {
                        let why = format!("told: {}", sign.says());
                        log::action(&format!("{}: {why}", session.id));
                        Entry::of_session(self.conn, &session, 0, now, &why)
                            .keep(self.conn, &session.id);
                        let (count, _) = Nudges {
                            note: NUDGES,
                            key: &session.id,
                        }
                        .sent(self.conn, session.began);
                        let sent = format!("{}:{}:{now}", session.began, count + 1);
                        let _ = keep::note_put(self.conn, NUDGES, &session.id, &sent);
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
            Act::CloseJudge(session) => {
                let _ = end::close(self.conn, self.state_dir, &session);
            }
        }
    }

    /// The watch's turn, at most once a minute: what `look` says is done.
    pub fn run(&mut self) {
        let now = clock::now();
        let last = keep::note_get(self.conn, LAST_RUN, "all")
            .ok()
            .flatten()
            .and_then(|text| text.parse::<i64>().ok())
            .unwrap_or(0);
        if now - last < EVERY {
            return;
        }
        let _ = keep::note_put(self.conn, LAST_RUN, "all", &now.to_string());
        // a sleep since the last look counts from here, whoever's tick comes first
        uncounted::tick();
        for act in self.look(now) {
            self.do_act(act, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Change;
    use crate::Session;
    use prw_core::store;
    use prw_core::table::Who;
    use prw_pr::item::ItemEvent;
    use prw_pr::items::PrItem;

    const T0: i64 = 1_000_000;
    const MINUTE: i64 = 60;

    struct World {
        dir: StateDir,
        conn: Connection,
    }

    impl Drop for World {
        fn drop(&mut self) {
            drop(std::fs::remove_dir_all(&self.dir));
        }
    }

    fn world(name: &str) -> World {
        let dir = StateDir::new(
            std::env::temp_dir().join(format!("prw-pulse-{}-{name}", std::process::id())),
        );
        let conn = store::open(&dir.join("pr-watch.db")).unwrap();
        World { dir, conn }
    }

    /// A session of `kind` on the PR, Working since a tool call at `T0`.
    fn working(w: &mut World, id: &str, kind: Kind) -> Record {
        on(w, (id, kind), ("acme-orders#171", ""))
    }

    /// The same on `pr` and the ticket `key`.
    fn on(w: &mut World, (id, kind): (&str, Kind), (pr, key): (&str, &str)) -> Record {
        if kind == Kind::Fix {
            finding(w, pr, "f1", &[ItemEvent::Found]);
        }
        let wanted = Record {
            id: id.into(),
            kind,
            pr: pr.into(),
            key: key.into(),
            claude: format!("claude-{id}"),
            since: T0 - 3600,
            began: T0 - 3600,
            state: "starting".into(),
            ..Record::default()
        };
        record::claim(&mut w.conn, &wanted, false).unwrap();
        let tool = Change {
            state: Some(Session::Working),
            event: "tool",
            tool: Some("Bash"),
            ..Change::default()
        };
        record::change(&mut w.conn, id, &tool, T0).unwrap();
        record::get(&w.conn, id).unwrap().unwrap()
    }

    /// A finding of `pr`, moved by the app through `events`.
    fn finding(w: &mut World, pr: &str, id: &str, events: &[ItemEvent]) {
        let mut reg = prw_core::table::Registry::default();
        prw_pr::register(&mut reg);
        keep::put_item(&mut w.conn, pr, id, "finding").unwrap();
        for event in events {
            let item = PrItem::of(pr, id).machine(&w.conn).unwrap();
            let moved = item.advance(*event, Who::App).send(&mut w.conn, &reg, T0);
            moved.unwrap();
        }
    }

    #[test]
    fn a_fix_session_hears_the_ids_it_owes_and_owes_nothing_when_none_is_left() {
        let mut w = world("owed");
        working(&mut w, "fix-1", Kind::Fix);
        let acts = look_at(&mut w, T0 + 16 * MINUTE);
        assert!(
            matches!(&acts[..], [.., Act::Nudge(_, _, items)] if items == "f1 (Open)"),
            "{acts:?}"
        );
        // the push carried the finding's fix: nothing waits for the fix session, so a stop is no sign (`signs`), and
        // the silence of one that still works names no item
        finding(&mut w, "acme-orders#171", "f1", &[ItemEvent::Carried]);
        let acts = look_at(&mut w, T0 + 16 * MINUTE);
        assert!(
            matches!(&acts[..], [.., Act::Nudge(_, Sign::Silent, items)] if items == "the work you were asked for"),
            "{acts:?}"
        );
    }

    fn look_at(w: &mut World, now: i64) -> Vec<Act> {
        Pulse::new(&mut w.conn, &w.dir).look(now)
    }

    fn nudges(acts: &[Act]) -> usize {
        acts.iter()
            .filter(|act| matches!(act, Act::Nudge(..)))
            .count()
    }

    fn looks(acts: &[Act]) -> usize {
        acts.iter()
            .filter(|act| matches!(act, Act::Look(..)))
            .count()
    }

    #[test]
    fn silent_14_minutes_no_sign_16_one_message() {
        let mut w = world("silent");
        working(&mut w, "fix-1", Kind::Fix);
        let mut at = |minutes| look_at(&mut w, T0 + minutes * MINUTE);
        assert_eq!(nudges(&at(14)), 0);
        let acts = at(16);
        assert_eq!(nudges(&acts), 1, "{acts:?}");
        assert!(
            matches!(&acts[..], [.., Act::Nudge(_, Sign::Silent, _)]),
            "{acts:?}"
        );
    }

    #[test]
    fn the_look_comes_only_10_minutes_after_the_message() {
        let mut w = world("look");
        let session = working(&mut w, "fix-1", Kind::Fix);
        let told = Told {
            sign: Sign::Silent,
            at: T0 + 16 * MINUTE,
            step: Step::Told,
        };
        Pulse::new(&mut w.conn, &w.dir).put_told(&session, told);
        let mut at = |minutes| look_at(&mut w, T0 + minutes * MINUTE);
        assert_eq!((nudges(&at(25)), looks(&at(25))), (0, 0), "9 minutes after");
        assert_eq!(
            (nudges(&at(26)), looks(&at(26))),
            (0, 1),
            "10 minutes after"
        );
    }

    #[test]
    fn a_sign_that_went_is_forgotten_and_a_given_up_one_is_not_looked_at_again() {
        let mut w = world("clear");
        let session = working(&mut w, "fix-1", Kind::Fix);
        let told = Told {
            sign: Sign::Silent,
            at: T0,
            step: Step::GivenUp,
        };
        Pulse::new(&mut w.conn, &w.dir).put_told(&session, told);
        let acts = look_at(&mut w, T0 + 40 * MINUTE);
        assert_eq!(looks(&acts), 0, "{acts:?}");
        let beating = look_at(&mut w, T0 + 2 * MINUTE);
        assert!(
            beating.iter().any(|act| matches!(act, Act::Clear(_))),
            "{beating:?}"
        );
    }

    #[test]
    fn a_sleep_over_the_gap_counts_as_nothing() {
        let mut w = world("sleep");
        working(&mut w, "fix-1", Kind::Fix);
        uncounted::paused(true, T0 + MINUTE);
        uncounted::paused(false, T0 + 31 * MINUTE);
        let acts = look_at(&mut w, T0 + 32 * MINUTE);
        assert_eq!(nudges(&acts), 0, "{acts:?}");
    }

    #[test]
    fn a_closed_idle_session_is_not_watched() {
        let mut w = world("closed");
        working(&mut w, "fix-1", Kind::Fix);
        record::set_state(&mut w.conn, "fix-1", Session::Ended).unwrap();
        assert_eq!(look_at(&mut w, T0 + 60 * MINUTE), []);
    }

    #[test]
    fn a_judge_that_made_its_move_is_closed() {
        let mut w = world("judge");
        let judge = working(&mut w, "fix-1-watch", Kind::Watch);
        record::set_state(&mut w.conn, "fix-1-watch", Session::Idle).unwrap();
        let acts = look_at(&mut w, T0 + MINUTE);
        assert_eq!(acts.len(), 1, "{acts:?}");
        assert!(matches!(&acts[0], Act::CloseJudge(closed) if closed.id == judge.id));
    }

    #[test]
    fn every_session_silent_at_once_is_a_wait_of_the_mac_and_one_alone_is_not() {
        let mut w = world("all");
        working(&mut w, "fix-1", Kind::Fix);
        on(&mut w, ("fix-2", Kind::Conflict), ("acme-orders#172", ""));
        let acts = look_at(&mut w, T0 + 20 * MINUTE);
        assert_eq!(nudges(&acts), 0, "{acts:?}");
        let beat = Change {
            state: Some(Session::Working),
            event: "tool",
            tool: Some("Bash"),
            ..Change::default()
        };
        record::change(&mut w.conn, "fix-2", &beat, T0 + 19 * MINUTE).unwrap();
        let acts = look_at(&mut w, T0 + 20 * MINUTE);
        assert_eq!(nudges(&acts), 1, "{acts:?}");
    }

    #[test]
    fn a_run_under_a_mac_wait_mark_is_not_silence() {
        let mut w = world("mark");
        let session = working(&mut w, "fix-1", Kind::Fix);
        let marks = w.dir.join("macwait");
        std::fs::create_dir_all(&marks).unwrap();
        let mark = macwait::Mark {
            pid: std::process::id(),
            since: clock::now(),
            folder: format!("{}/work", w.dir.display()),
            key: None,
        };
        std::fs::write(marks.join("1.json"), serde_json::to_string(&mark).unwrap()).unwrap();
        let mut under = session.clone();
        under.folder = w.dir.display().to_string();
        assert!(waits_for_the_mac(&Macwait::new(&w.dir).live(), &under));
        assert!(!waits_for_the_mac(&Macwait::new(&w.dir).live(), &session));
    }

    #[test]
    fn the_session_that_works_a_pr_beats_for_its_clock() {
        let mut w = world("beat");
        working(&mut w, "fix-1", Kind::Fix);
        let acts = look_at(&mut w, T0 + MINUTE);
        assert!(
            acts.contains(&Act::Beat("acme-orders#171".into(), T0)),
            "{acts:?}"
        );
        keep::note_put(&mut w.conn, OWNER_BEAT, "acme-orders#171", &T0.to_string()).unwrap();
        let acts = look_at(&mut w, T0 + MINUTE);
        assert!(
            !acts.iter().any(|act| matches!(act, Act::Beat(..))),
            "{acts:?}"
        );
    }

    #[test]
    fn a_keep_going_message_of_the_last_10_minutes_counts_as_the_message() {
        let mut w = world("count");
        let session = on(
            &mut w,
            ("plan-1", Kind::Plan),
            ("acme-orders#171", "SHOP-1"),
        );
        let sent = format!("{}:1:{}", session.began, T0 + 12 * MINUTE);
        keep::note_put(&mut w.conn, "ticketgoon", "SHOP-1", &sent).unwrap();
        let acts = look_at(&mut w, T0 + 16 * MINUTE);
        assert_eq!(nudges(&acts), 0, "{acts:?}");
        let counted = Act::Count(session, Sign::Silent, T0 + 12 * MINUTE);
        assert!(acts.contains(&counted), "{acts:?}");
    }

    #[test]
    fn a_sign_gets_one_look_and_the_watch_sends_two_messages_a_start() {
        let mut w = world("once");
        let session = working(&mut w, "fix-1", Kind::Fix);
        let looked = Told {
            sign: Sign::Silent,
            at: T0,
            step: Step::Looked,
        };
        Pulse::new(&mut w.conn, &w.dir).put_told(&session, looked);
        let acts = look_at(&mut w, T0 + 60 * MINUTE);
        assert_eq!(looks(&acts), 0, "{acts:?}");

        keep::note_del(&mut w.conn, SIGN, "fix-1").unwrap();
        let sent = format!("{}:{}:{T0}", session.began, keepgoing::LIMIT);
        keep::note_put(&mut w.conn, NUDGES, "fix-1", &sent).unwrap();
        let at = T0 + 30 * MINUTE;
        let acts = look_at(&mut w, at);
        assert_eq!(nudges(&acts), 0, "{acts:?}");
        assert!(
            acts.contains(&Act::Count(session, Sign::Silent, at)),
            "{acts:?}"
        );
    }

    #[test]
    fn a_session_you_stopped_telling_gets_no_message() {
        let mut w = world("stopped");
        working(&mut w, "fix-1", Kind::Fix);
        tell::stop(&mut w.conn, "acme-orders#171", "fix-1").unwrap();
        let acts = look_at(&mut w, T0 + 16 * MINUTE);
        assert_eq!(nudges(&acts), 0, "{acts:?}");
    }

    #[test]
    fn the_later_beat_of_two_sessions_on_one_pr_stays() {
        let mut w = world("beats");
        let mut pulse = Pulse::new(&mut w.conn, &w.dir);
        pulse.do_act(Act::Beat("acme-orders#171".into(), 100), 0);
        pulse.do_act(Act::Beat("acme-orders#171".into(), 50), 0);
        let kept = keep::note_get(&w.conn, OWNER_BEAT, "acme-orders#171").unwrap();
        assert_eq!(kept.as_deref(), Some("100"));
    }
}
