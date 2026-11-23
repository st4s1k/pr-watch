//! A ticket as prw holds it: its key and the row the door kept for its step. Its actions are methods: callers ask the
//! ticket to move, they do not build the door's call. A ticket with no step yet has no row; its first move makes one.

use crate::read::Read;
use crate::Error;
use prw_core::config::Settings;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use prw_core::door::{self, Advance, Kept, Machine, Moved, Refused};
use prw_core::session::client::Client;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::{Owner, Registry, Who};
use prw_core::wire::Failure;
use prw_core::{clock, keep, log, uncounted};
use prw_errors::Report;
use prw_pr::reread::Found;
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::record::Record;
use serde_json::Value;

use crate::branches::Branches;
use crate::button::Button;
use crate::claims::Claims;
use crate::ended::Ended;
use crate::event::StepEvent;
use crate::flow::TABLE;
use crate::left::Left;
use crate::onbase::OnBase;
use crate::points::Story as StoryRows;
use crate::reopen::Reopen;
use crate::step::Step;
use crate::who::OnTicket;
use crate::work::Work;
use crate::{
    prs::{self, Pr},
    read,
};

/// What Jira says of a step that is still here after the check read it.
const JIRA_SAYS: &str = ", Jira still says yours, not done";

pub const STALE: &str = "This ticket changed: reload";

/// The version a click carries: a number, or the text of one. Anything else read nothing the table has.
fn version_of(sent: &Value) -> Option<i64> {
    sent.as_i64().or_else(|| sent.as_str()?.trim().parse().ok())
}

/// Whether a live session works on a ticket: it plans or builds.
fn is_work(one: &Record) -> bool {
    one.kind.on_ticket()
}

pub struct Ticket {
    machine: Machine<Step>,
}

impl Ticket {
    /// The ticket `key` with the step row kept for it, if it has one.
    pub fn of(conn: &Connection, key: &str) -> Ticket {
        Ticket {
            machine: Machine::of(key, door::Kept::read(conn, TABLE, key).ok().flatten()),
        }
    }

    pub fn key(&self) -> &str {
        self.machine.key()
    }

    fn kept(&self) -> Option<&Kept> {
        self.machine.row()
    }

    /// The row's version; 0 with none.
    pub fn version(&self) -> i64 {
        self.machine.version()
    }

    /// The tickets of `rows` that have a step, by key.
    pub fn with_steps(conn: &Connection, rows: &[&Value]) -> HashMap<String, Ticket> {
        rows.iter()
            .filter_map(|row| row["key"].as_str())
            .map(|key| (key.to_string(), Ticket::of(conn, key)))
            .filter(|(_, ticket)| ticket.has_step())
            .collect()
    }

    /// The repair of every step a refused claim parked, from before a claim asked the step table first: no step
    /// after Done clears that park.
    pub fn unpark_claimed(conn: &mut Connection) -> Result<usize, Failure> {
        let claimed = Refused {
            tbl: TABLE,
            event: StepEvent::Claimed.as_str(),
        };
        claimed.unpark(conn)
    }

    /// The ticket has its card on My PRs: its step is on, from Read to Moving in Jira. Over has none: nothing there is
    /// yours to press, and a closed PR is no merge.
    pub fn on_prs_card(&self) -> bool {
        self.step().is_some_and(|step| {
            !matches!(
                step,
                Step::Done | Step::Stopped | Step::NotYours | Step::Over
            )
        })
    }

    pub fn has_step(&self) -> bool {
        self.kept().is_some_and(|kept| !kept.state.is_empty())
    }

    /// The step is parked: it waits for your call.
    pub fn is_parked(&self) -> bool {
        self.kept().is_some_and(|kept| kept.parked)
    }

    /// The word the db keeps for its step; empty with none.
    pub fn id(&self) -> &str {
        self.kept().map_or("", |kept| kept.state.as_str())
    }

    /// The word the row keeps, empty or not; none when the ticket has no row.
    pub fn kept_state(&self) -> Option<&str> {
        self.kept().map(|kept| kept.state.as_str())
    }

    /// The word the db keeps for its step, none before a start.
    pub fn step_word(&self) -> Option<String> {
        self.has_step().then(|| self.id().to_string())
    }

    /// Whether the step is one a build session works in the folder at, before its PR opens.
    fn is_working(&self) -> bool {
        matches!(self.step(), Some(Step::Build | Step::Test))
    }

    /// The step the db word names, if it names one.
    pub fn step(&self) -> Option<Step> {
        self.machine.state()
    }

    /// When the step was entered, if it has one.
    pub fn since(&self) -> Option<i64> {
        self.kept()
            .filter(|kept| !kept.state.is_empty())
            .map(|kept| kept.since)
    }

    /// Takes the ticket out of the step table: it has no step and starts over.
    pub fn forget(&self, conn: &mut Connection) -> Result<bool, Error> {
        door::Kept::forget(conn, TABLE, self.key()).map_err(Error::from)
    }

    /// The plan and build sessions of this ticket alive now.
    pub fn sessions(&self, conn: &Connection) -> Vec<Record> {
        Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.key == self.key() && is_work(one))
            .collect()
    }

    /// The plan or build session of this ticket that still waits for its first hook word.
    pub fn starting(&self, conn: &Connection) -> Option<Record> {
        self.sessions(conn)
            .into_iter()
            .find(|one| one.state == "starting")
    }

    /// The version a click pinned: none when it sent none (a script or a test), the kept one when it matches. A click
    /// that read another version is refused as stale.
    pub fn pinned(&self, sent: &Value) -> Result<Option<i64>, Error> {
        if sent.is_null() {
            return Ok(None);
        }
        let read = version_of(sent).ok_or(Error::Stale)?;
        if read == self.version() {
            Ok(Some(read))
        } else {
            Err(Error::Stale)
        }
    }

    /// Why Start is refused on a ticket with a PR of yours in any state: the line that names it ("PRJ-1 already has a
    /// PR: orders #167").
    pub fn pr_hold(&self, conn: &Connection) -> Option<String> {
        let key = self.key();
        match Pr::by_ticket(conn).get(key).and_then(|prs| prs.first()) {
            Some(pr) => Some(format!(
                "{key} already has a PR: {} #{}",
                pr.repo, pr.number
            )),
            None => Pr::delivered(conn, key).then(|| format!("{key} already has a merged PR")),
        }
    }

    /// `advance` through the door; a Build it also shows in the mirror.
    fn send(
        &self,
        conn: &mut Connection,
        reg: &Registry,
        advance: Advance<Step>,
        now: i64,
    ) -> Result<Moved, Error> {
        let (event, who) = (advance.event(), advance.who());
        let moved = advance.send(conn, reg, now)?;
        if event == StepEvent::BuildIt {
            crate::mirror::Mirror {
                key: self.key(),
                now,
            }
            .built(conn, who);
        }
        Ok(moved)
    }

    /// True when the step table has a row for `event` by `who` from this ticket's step: the door would not refuse it
    /// as no next step.
    pub fn takes(&self, reg: &Registry, event: StepEvent, who: Who) -> bool {
        reg.table(TABLE)
            .is_some_and(|table| table.row(self.kept_state(), event.as_str(), who).is_some())
    }

    /// `event` on this ticket's step by `who`, the job of the state it leads to named for the door.
    pub fn advance(
        &self,
        (conn, reg): (&mut Connection, &Registry),
        (event, why): (StepEvent, &str),
        who: Who,
        now: i64,
    ) -> Result<Moved, Error> {
        // the job of the state the event leads to: asked of the table before the move
        let job_kind = reg.table(TABLE).and_then(|table| {
            let to = table
                .next_from(self.kept()?.state.as_str())
                .find(|row| row.event == event.as_str())?
                .to;
            match table.state(to)?.owner {
                Owner::Session(kind) => Some(kind.word()),
                Owner::Itself | Owner::You | Owner::App | Owner::Github | Owner::Nobody => None,
            }
        });
        let advance = self.machine.advance(event, who).why(why).job(job_kind);
        self.send(conn, reg, advance, now)
    }

    /// A click of My tickets: `event` as you, pinned to the version the page showed. A click with no version moves on
    /// whatever is kept, one with another version is refused as `Error::Stale`.
    pub fn press(
        &self,
        at: (&mut Connection, &Registry),
        event: StepEvent,
        version: &Value,
        now: i64,
    ) -> Result<(), Error> {
        let pinned = self.pinned(version)?;
        self.move_as(at, (event, Who::You), pinned, now)
    }

    /// `event` as `who`, pinned to `version` when given: you press, or the app's Plan by itself starts it.
    pub fn move_as(
        &self,
        at: (&mut Connection, &Registry),
        (event, who): (StepEvent, Who),
        version: Option<i64>,
        now: i64,
    ) -> Result<(), Error> {
        let (conn, reg) = at;
        let why = if who == Who::You {
            "pressed on My tickets"
        } else {
            "Plan by itself"
        };
        let advance = self.machine.advance(event, who).pinned(version).why(why);
        self.send(conn, reg, advance, now).map(|_| ())
    }

    /// A subtask whose sibling is not done waits for it: the check starts its plan when the sibling ends.
    pub fn wait(&self, conn: &mut Connection, reg: &Registry, now: i64) -> Option<String> {
        let advance = self
            .machine
            .advance(StepEvent::Wait, Who::App)
            .why("its sibling is not done");
        self.send(conn, reg, advance, now)
            .ok()
            .map(|_| format!("{}: waits for its sibling", self.key()))
    }

    /// Whether a session is told to finish this ticket: Finish in Jira is on and the ticket has a plan or build
    /// session. `tell_to_finish` and the late rule (`finish_late`) both ask here, so nobody is late who was never told.
    pub fn told(&self, conn: &Connection, state_dir: &StateDir) -> bool {
        Self::finishes(state_dir) && self.last_session(conn).is_some()
    }

    /// Whether Settings › Tickets › Finish in Jira is on.
    pub(crate) fn finishes(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("tickets")["finish_in_jira"]
            .as_bool()
            .unwrap_or(true)
    }

    /// The ticket's session told to finish, once: the move to finishing is once. A session that still runs hears it; one
    /// that ended is taken up again with its memory. A ticket with no session of PR Watch's starts none here (Start
    /// does), and with Finish in Jira off none is told.
    pub(crate) fn tell_to_finish(
        conn: &mut Connection,
        state_dir: &StateDir,
        key: &str,
    ) -> Option<String> {
        if !Ticket::of(conn, key).told(conn, state_dir) {
            return None;
        }
        let read = Read::kept(conn);
        let rows = read::all(&read);
        let prs = Pr::by_ticket(conn);
        let story = StoryRows::around(&rows, key, &prs);
        let word = merged_word(key, &Pr::merged_number(conn, key), &story);
        Some(
            match Ticket::of(conn, key).tell_merged(state_dir, conn, &word) {
                Ok(id) => format!("{key}: finishing: session {id} told"),
                Err(why) => format!("{key}: the session was not told: {why}"),
            },
        )
    }

    fn reported(conn: &Connection, key: &str) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(LATE_KIND, key)
            .ok()
            .flatten()?
            .parse()
            .ok()
    }

    /// The one record in Errors of the stay at finishing since `since`; the line for the log.
    fn report_late(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        since: i64,
        limit: i64,
    ) -> String {
        let key = self.key();
        let number = Pr::merged_number(conn, key);
        let what =
            format!("{key}: its session did not finish the delivery after PR #{number} merged");
        let mut error = Report::new(&format!("finish-late:{key}"), "error", &what);
        error.detail = Some(format!(
            "It did not say `step {key} done` within {} hours of the merge.",
            limit / 3600
        ));
        error.send(state_dir);
        let _ = keep::Keep::on(conn).note_put(LATE_KIND, key, &since.to_string());
        log::action(&what);
        what
    }

    /// The line saying a branch on origin names this ticket (someone is on it by hand); none when no branch does. A
    /// branch that cannot be looked up is no answer: an error.
    fn on_origin(&self, state_dir: &StateDir) -> Result<Option<String>, Error> {
        let key = self.key();
        let found = Branches { state_dir }.naming(key).map_err(|why| {
            Error::Refused(format!(
                "{key}: its branches on origin cannot be read: {why}"
            ))
        })?;
        Ok((!found.is_empty()).then(|| {
            format!(
                "{key}: someone is on it, a branch on origin names it ({})",
                found.join(", ")
            )
        }))
    }

    /// What pr-watch.db shows of someone, not PR Watch, on this ticket: a PR of any state that names it (the ticket's
    /// own PRs included), else an open PR of a teammate that names it. A line names what was found.
    pub fn on_it_by_pr(&self, conn: &Connection) -> Option<String> {
        let key = self.key();
        if let Some(pr) = Pr::by_ticket(conn)
            .get(key)
            .and_then(|list| prs::shown(list))
        {
            return Some(format!("{key}: on it by hand: {} #{}", pr.repo, pr.number));
        }
        OnTicket { conn, key }.teammate_pr()
    }

    /// The guard of a move into the planning steps: for a delivered ticket (done, or a merged PR and no step) and a fix of
    /// one that Jira reopened only an open PR holds it (`on_it_now`), a claim does not (Jira's reopen goes back to Plan,
    /// where Start is refused while claimed); else a claim on the ticket, then `on_it_by_pr`.
    pub fn on_it_before_plan(&self, conn: &Connection) -> Option<String> {
        if Reopen::delivered(conn, self) || Reopen::fixing(conn, self.key()) {
            return self.on_it_now(conn);
        }
        Claims::held(conn, self.key()).or_else(|| self.on_it_by_pr(conn))
    }

    /// Someone on the ticket now: your open PR (it is on it by hand), else a teammate's open PR. A merged PR is no one
    /// on the ticket.
    pub fn on_it_now(&self, conn: &Connection) -> Option<String> {
        let key = self.key();
        if let Some(pr) = Pr::by_ticket(conn)
            .get(key)
            .and_then(|list| prs::open(list))
        {
            return Some(format!("{key}: on it by hand: {} #{}", pr.repo, pr.number));
        }
        OnTicket { conn, key }.teammate_pr()
    }

    /// The one check of "someone is already on it" (dev/specs/ticket-states.md, decision 3), minus the claims: a PR
    /// (`on_it_by_pr`), else a branch on origin that names it. A ticket PR Watch's own session worked on has its own
    /// branch, so with a session of PR Watch's on it only a PR counts. A line names what was found; none when nobody
    /// is on it; an error when a branch cannot be looked up. With `own_pr_counts` false (a give-back) a PR of yours is
    /// no one else on the ticket: only a teammate's PR, else a branch on origin with no PR of yours and no session,
    /// counts.
    pub fn found(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        own_pr_counts: bool,
    ) -> Result<Option<String>, Error> {
        let key = self.key();
        let by_pr = if own_pr_counts {
            self.on_it_by_pr(conn)
        } else {
            OnTicket { conn, key }.teammate_pr()
        };
        if by_pr.is_some() {
            return Ok(by_pr);
        }
        if Pr::by_ticket(conn).contains_key(key) || !(Button { conn, key }).no_session() {
            return Ok(None);
        }
        self.on_origin(state_dir)
    }

    /// `found`, and a claim on it (or on its story) too: what every way into Starting asks first.
    pub fn on_it(&self, state_dir: &StateDir, conn: &Connection) -> Result<Option<String>, Error> {
        match Claims::held(conn, self.key()) {
            Some(line) => Ok(Some(line)),
            None => self.found(state_dir, conn, true),
        }
    }

    /// Start on this ticket: its repo picked, a checkout of its own, the step read, the plan session launched. A
    /// start that cannot launch leaves nothing kept. On a stopped ticket Start is Resume.
    pub fn start(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        self.start_by(state_dir, reg, conn, version, Who::You, now)
    }

    /// Start as `who`: you, or the app when Plan by itself starts it.
    pub fn start_by(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        who: Who,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key();
        let pinned = self.pinned(version)?;
        match self.step_word().as_deref() {
            None => {}
            Some("stopped") if who == Who::You => {
                return self.resume(state_dir, reg, conn, version, now)
            }
            Some("plan") if (Reopen { state_dir, key }).waits(conn) => {
                return (Reopen { state_dir, key }).start(conn)
            }
            Some(_) if who == Who::You && Ended { state_dir }.of(conn, key).is_some() => {
                return Ended { state_dir }.resume(conn, key)
            }
            Some(state) => {
                return Err(Error::Refused(format!(
                    "{key} is already {}",
                    state.replace('_', " ")
                )))
            }
        }
        if let Some(line) = Claims::held(conn, key) {
            return Err(Error::Refused(line));
        }
        if let Some(line) = self.pr_hold(conn) {
            return Err(Error::Refused(line)); // a PR in any state: not started
        }
        let on_ticket = OnTicket { conn, key };
        if let Some(line) = on_ticket.teammate_pr() {
            return Err(Error::Refused(line));
        }
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let row = rows
            .iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        if row["mine"] != true {
            return Err(Error::Refused(format!("{key} is not yours in Jira")));
        }
        if who == Who::You && row["category"] == read::PROGRESS {
            if let Some(line) = self.on_origin(state_dir)? {
                return Err(Error::Refused(line));
            }
        }
        let work = Work::prepare(state_dir, conn, row)?;
        self.move_as((conn, reg), (StepEvent::Read, who), pinned, now)?;
        work.keep(conn, key)?;
        Left::keep_sprint(conn, row);
        match work.launch_plan(state_dir, row, false) {
            Ok(said) => {
                log::action(&format!("tickets: {key} started in {}", work.repo));
                Ok(said)
            }
            Err(why) => {
                let _ = self.forget(conn);
                Err(why.into())
            }
        }
    }

    /// The ticket's step is plan and no session works on it: the conversation it had goes on, or, with none, its plan
    /// session starts. Done for a subtask whose sibling ended and for a ticket you let go.
    pub fn begin_plan(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        row: &Value,
    ) -> Result<String, Error> {
        let key = self.key();
        if !self.sessions(conn).is_empty() {
            return Ok(format!("{key}: a session works on it"));
        }
        if let Some(line) = self.on_it(state_dir, conn)? {
            return Err(Error::Refused(line));
        }
        if let Some(session) = self.last_session(conn) {
            self.go_on(
                state_dir,
                conn,
                &session,
                "Go on with the plan: the ticket is yours to work on again.",
            )?;
            return Ok(format!("{key}: session {} goes on", session.id));
        }
        let work = self.work_for(state_dir, conn, row)?;
        Ok(work.launch_plan(state_dir, row, true)?)
    }

    /// Where the ticket works: kept from its start, else prepared now from its row.
    fn work_for(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        row: &Value,
    ) -> Result<Work, Error> {
        let key = self.key();
        if let Some(work) = Work::of(conn, key) {
            return Ok(work);
        }
        let work = Work::prepare(state_dir, conn, row)?;
        work.keep(conn, key)?;
        Left::keep_sprint(conn, row);
        Ok(work)
    }

    /// A stopped ticket that no session was ever on, or whose session wrote no conversation, starts its plan session
    /// again, as the step Read.
    pub(crate) fn fresh_plan(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
    ) -> Result<String, Error> {
        let key = self.key();
        let data = Read::kept(conn);
        let row = read::all(&data)
            .into_iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let work = self.work_for(state_dir, conn, row)?;
        let at_plan = Ticket::of(conn, key).step() == Some(Step::Plan);
        Ok(work.launch_plan(state_dir, row, at_plan)?)
    }

    /// `session` goes on with `text`; the ticket owns the choice, and a record with no conversation counts as no
    /// session: the plan starts again with its full brief, on the same record and id.
    pub(crate) fn go_on(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        session: &Record,
        text: &str,
    ) -> Result<(), Error> {
        if session.has_conversation(Path::new(&session.folder)) {
            if session.kind == Kind::Build && self.is_working() {
                let text = Self::with_base_line(state_dir, conn, &session.key, text);
                return Ok(session.go_on(state_dir, &text)?);
            }
            Ok(session.go_on(state_dir, text)?)
        } else {
            self.fresh_plan(state_dir, conn).map(drop)
        }
    }

    /// Stop on this ticket: the step stops, its plan and build sessions end. Its branch, folder and plan stay.
    pub fn stop(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let pinned = self.pinned(version)?;
        self.move_as((conn, reg), (StepEvent::Stop, Who::You), pinned, now)?;
        let ended: Vec<String> = self
            .sessions(conn)
            .iter()
            .filter_map(|session| {
                End::of(state_dir)
                    .close(conn, session)
                    .ok()
                    .map(|()| session.id.clone())
            })
            .collect();
        Ok(format!(
            "{}: stopped, {} session(s) ended",
            self.key(),
            ended.len()
        ))
    }

    /// The session of this ticket that goes on: its build once Build it started one (the plan's record stays, ended),
    /// else its plan; the newest of the kind.
    pub fn last_session(&self, conn: &Connection) -> Option<Record> {
        Record::all(conn)
            .ok()?
            .into_iter()
            .filter(|one| one.key == self.key() && one.kind.on_ticket())
            .max_by_key(|one| (one.kind == Kind::Build, one.began))
    }

    /// Read the step again at its limit: a live plan or build session decides by its own report, so there is no move;
    /// none ever on the ticket stops the step; one that ended is named and the step stays. Jira was read by the check
    /// before, so a step still here is yours and not done. The words name each thing found.
    pub fn reread(&self, conn: &Connection) -> Found<StepEvent> {
        if let Some(one) = self.sessions(conn).first() {
            return Found {
                words: format!(
                    "its {} session {} lives{JIRA_SAYS}",
                    one.kind.word(),
                    one.id
                ),
                to: None,
            };
        }
        match self.last_session(conn) {
            Some(one) => Found {
                words: format!(
                    "its {} session ended and none lives{JIRA_SAYS}",
                    one.kind.word()
                ),
                to: None,
            },
            None => Found {
                words: format!("no plan or build session was ever on it{JIRA_SAYS}"),
                to: Some(StepEvent::Stop),
            },
        }
    }

    /// Resume on a stopped ticket: the step reads again, its conversation goes on (`claude --resume`, the same id).
    pub fn resume(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let key = self.key();
        let pinned = self.pinned(version)?;
        let session = self.last_session(conn);
        if let Some(line) = self.on_it(state_dir, conn)? {
            return Err(Error::Refused(line));
        }
        self.move_as((conn, reg), (StepEvent::Resume, Who::You), pinned, now)?;
        let resumed = match &session {
            Some(session) => self
                .go_on(state_dir, conn, session, session.go_on_words())
                .map(|()| format!("{key}: resumed, session {} goes on", session.id)),
            None => self.fresh_plan(state_dir, conn),
        };
        if resumed.is_err() {
            let _ = self.move_as((conn, reg), (StepEvent::Stop, Who::You), None, now);
        }
        resumed
    }

    /// Build it, after the step moved to Building: the plan session's conversation goes on as the build session.
    pub fn build_session(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
    ) -> Result<String, Error> {
        let key = self.key();
        let Some(session) = self.last_session(conn) else {
            return Ok(format!(
                "{key}: building; no session of PR Watch's is on it to go on"
            ));
        };
        let input = Self::with_base_line(
            state_dir,
            conn,
            key,
            "Build it: your user said yes to the plan. Go on with the build, as the prw:prw-pr-implement skill says.",
        );
        let input = input.as_str();
        for live in self.sessions(conn) {
            End::of(state_dir).close(conn, &live)?;
        }
        if session.kind == Kind::Build {
            Launcher::of(state_dir).resume_with(&session.id, input)?;
            return Ok(format!("{key}: building, session {} goes on", session.id));
        }
        let id = Self::build_from(state_dir, &session, input)?;
        Ok(format!(
            "{key}: building, session {id} goes on from {}",
            session.id
        ))
    }

    /// `text`, and a line after it when the folder of `key` was not put on the plan's base.
    pub(crate) fn with_base_line(
        state_dir: &StateDir,
        conn: &mut Connection,
        key: &str,
        text: &str,
    ) -> String {
        match OnBase::start_line(state_dir, conn, key) {
            Some(line) => format!("{text}\n{line}"),
            None => text.to_string(),
        }
    }

    /// The plan's conversation goes on in a build session of its own, named for what it is, hearing `input`; the plan's
    /// record stays ended. The new session's id.
    fn build_from(state_dir: &StateDir, plan: &Record, input: &str) -> Result<String, Error> {
        let job = Job {
            kind: Kind::Build,
            repo: plan.repo(),
            pr: "",
            ticket: &plan.key,
            folder: Some(plan.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            input,
            short: false,
        };
        let (Started::Started(id) | Started::Has(id)) =
            Launcher::of(state_dir).start_from(&job, &plan.claude)?;
        Ok(id)
    }

    /// Tell the ticket's session (live: the text goes in; ended: its conversation is taken up again with it). A
    /// subtask with no session of its own is worked by its story's, which hears it.
    pub fn tell(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        text: &str,
    ) -> Result<String, Error> {
        let key = self.key();
        let session = self
            .last_session(conn)
            .or_else(|| Ticket::of(conn, &Story::of(conn, key).key).last_session(conn))
            .ok_or_else(|| Error::Refused(format!("{key} has no session")))?;
        Self::tell_session(state_dir, conn, &session, text)
    }

    /// Tell the merged word: to the build session of the ticket (or its story), never to a plan session, whose words
    /// do not include the delivery's. With none, the plan's conversation goes on as a build session that hears it.
    pub fn tell_merged(
        &self,
        state_dir: &StateDir,
        conn: &mut Connection,
        text: &str,
    ) -> Result<String, Error> {
        match self
            .merged_hearer(conn)
            .ok_or_else(|| Error::Refused(format!("{} has no session", self.key())))?
        {
            Hearer::Build(build) => Self::tell_session(state_dir, conn, &build, text),
            Hearer::Plan(plan) => {
                let text = prw_sessions::story::StoryLine::of(state_dir).added(&plan, text);
                Self::build_from(state_dir, &plan, &text)
            }
        }
    }

    /// Who hears the merged word: the build session of the ticket (or its story); with none, the plan whose
    /// conversation goes on as one.
    pub(crate) fn merged_hearer(&self, conn: &Connection) -> Option<Hearer> {
        let story = Ticket::of(conn, &Story::of(conn, self.key()).key);
        match self.build_record(conn).or_else(|| story.build_record(conn)) {
            Some(build) => Some(Hearer::Build(build)),
            None => self
                .last_session(conn)
                .or_else(|| story.last_session(conn))
                .map(Hearer::Plan),
        }
    }

    /// The newest build session record of this ticket, live or ended.
    fn build_record(&self, conn: &Connection) -> Option<Record> {
        Record::all(conn)
            .ok()?
            .into_iter()
            .filter(|one| one.key == self.key() && one.kind == Kind::Build)
            .max_by_key(|one| one.began)
    }

    pub(crate) fn tell_session(
        state_dir: &StateDir,
        conn: &Connection,
        session: &Record,
        text: &str,
    ) -> Result<String, Error> {
        let text = &prw_sessions::story::StoryLine::of(state_dir).added(session, text);
        if Ticket::of(conn, &session.key)
            .sessions(conn)
            .iter()
            .any(|one| one.id == session.id)
        {
            Client::new(state_dir).send(&session.host, text)?;
        } else {
            session.go_on(state_dir, text)?;
        }
        Ok(session.id.clone())
    }
}

/// Who hears the merged word (`Ticket::merged_hearer`).
pub(crate) enum Hearer {
    Build(Record),
    Plan(Record),
}

// The end of a ticket's work: after the last PR merged, the build session finishes the delivery (the pr-implement
// skill's "After the merge": the PR's description made true, the QA note in the story's status comment) and says
// `step <KEY> done`. Settings › Tickets › Finish in Jira (`tickets.finish_in_jira`, on by default) lets it; off, no
// session is told and Jira's own Done ends the step. Jira's move after the merge is moves.rs's, not the session's,
// and so are a merged subtask's Waiting on and Not changed lines of the story's status comment (mergedlines.rs), with
// Finish in Jira on or off.
/// What the session is told when its last PR merged. A subtask whose story has another subtask open is told the
/// story's QA note is not its own. The story's last merge (or a ticket with no story) writes the one note, about every
/// merged subtask, listed one per line.
pub(crate) fn merged_word(key: &str, number: &str, story: &StoryRows) -> String {
    let head = format!(
        "PR Watch: {key}'s PR #{number} merged. Finish the delivery now by the prw:prw-pr-implement skill's \"After the \
         merge\""
    );
    let then = format!("then `step {key} done`.");
    if !story.has_subtasks() {
        return format!(
            "{head}. This is the last merge of the story: write its one QA note, about your change. {then}"
        );
    }
    if let Some(open) = story.open() {
        return format!(
            "{head}. The story's QA note is not yours, because {open} is still open: skip the QA call and `prw jira \
             qa`, and leave For QA as it is. {then}"
        );
    }
    let lines: Vec<String> = story
        .merged()
        .iter()
        .map(|(sub, title, prs)| format!("- {sub} {title} ({})", prs.join(", ")))
        .collect();
    format!(
        "{head}. This is the last merge of the story: write its one QA note, about every merged subtask:\n{}\n{then}",
        lines.join("\n")
    )
}

// A ticket at finishing that nobody finishes goes to Over (the step table's `late`, by the check). Its session is
// told once to finish (`tell_to_finish`) and has the step table's Finishing limit to say `step <KEY> done`. After that, one
// record in Errors (once per stay at finishing; none for a stay older than that limit plus a day, which was before PR
// Watch looked), the
// ticket's session ends and the step is over. With no plan or build session on the ticket nobody was told
// (`Ticket::told`): the step is over at once, with no record. With Finish in Jira off the rule does nothing: Jira's
// own Done ends the step. No timer: the step's stamp is the clock.
const LATE_KIND: &str = "finish late";
const LATE_STALE: i64 = clock::DAY;
const LATE_BY: Who = Who::Check;

/// Whether the stay at finishing since `since` is late at `now` and not reported yet (`reported`: the `since` of the
/// stay that was). `limit`: the seconds the step table gives Finishing. The wait counts awake time, as the table's
/// `overdue` does, so the two never disagree about a stay the Mac slept through.
fn due(since: i64, now: i64, limit: i64, reported: Option<i64>) -> bool {
    let waited = uncounted::awake(since, now);
    (limit..=limit + LATE_STALE).contains(&waited) && reported != Some(since)
}

/// The check's turn: each ticket at finishing that nobody finishes is over. One whose session is late gets its one
/// record in Errors first, and its session ends.
pub(crate) fn finish_late(
    state_dir: &StateDir,
    reg: &Registry,
    conn: &mut Connection,
    now: i64,
) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(finishing) = reg.table(TABLE).and_then(|step| step.state("finishing")) else {
        return lines;
    };
    if !Ticket::finishes(state_dir) {
        return lines;
    }
    let settings = Settings::of(state_dir);
    let limit = i64::from(finishing.minutes(&settings).unwrap_or(0)) * 60;
    for one in door::KeyState::list(conn, reg, None).unwrap_or_default() {
        let Some(since) = clock::parse(&one.since)
            .filter(|_| one.tbl == "step" && one.state == "finishing" && !one.parked)
        else {
            continue;
        };
        let ticket = Ticket::of(conn, &one.key);
        let why = if !ticket.told(conn, state_dir) {
            "no session of PR Watch's is on it"
        } else if finishing.overdue(since, now, &settings) {
            if due(since, now, limit, Ticket::reported(conn, &one.key)) {
                lines.push(ticket.report_late(state_dir, conn, since, limit));
            }
            for session in ticket.sessions(conn) {
                if let Err(why) = End::of(state_dir).close(conn, &session) {
                    lines.push(format!(
                        "{}: session {} did not end: {why}",
                        one.key, session.id
                    ));
                }
            }
            "its session did not finish the delivery"
        } else {
            continue;
        };
        match ticket.advance((conn, reg), (StepEvent::Late, why), LATE_BY, now) {
            Ok(Moved::Moved { from, to, .. }) => {
                let line = format!("{}: {from} → {to}: {why}", one.key);
                log::action(&line);
                lines.push(line);
            }
            Ok(Moved::Same { .. }) => {}
            Err(line) => lines.push(format!("{}: not moved to over: {line}", one.key)),
        }
    }
    lines
}

// The clicks that start, stop and resume a ticket's work, as methods of the ticket: Start (the repo pick, a checkout
// of its own, the plan session), Stop, Resume, Build it's session and a word told to its session. Plan and build are
// one conversation: Build it takes the plan session's Claude id up again as the build kind. Every click is one move
// of the ticket's step by you, with the version the page showed, written before anything starts. Where it works is
// work.rs's.

#[cfg(test)]
#[path = "tests/ticket.rs"]
mod tests;
