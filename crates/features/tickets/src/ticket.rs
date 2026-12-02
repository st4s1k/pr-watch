use crate::read::Read;
use crate::Error;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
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
use prw_sessions::options::{Job, Pass};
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

const JIRA_SAYS: &str = ", Jira still says yours, not done";

pub const STALE: &str = "This ticket changed: reload";

fn version_of(sent: &Value) -> Option<i64> {
    sent.as_i64().or_else(|| sent.as_str()?.trim().parse().ok())
}

fn is_work(one: &Record) -> bool {
    one.kind.on_ticket()
}

pub struct Ticket {
    machine: Machine<Step>,
}

impl Ticket {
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

    pub fn version(&self) -> i64 {
        self.machine.version()
    }

    pub fn with_steps(conn: &Connection, rows: &[&Value]) -> HashMap<String, Ticket> {
        rows.iter()
            .filter_map(|row| row["key"].as_str())
            .map(|key| (key.to_string(), Ticket::of(conn, key)))
            .filter(|(_, ticket)| ticket.has_step())
            .collect()
    }

    pub fn unpark_claimed(conn: &mut Connection) -> Result<usize, Failure> {
        let claimed = Refused {
            tbl: TABLE,
            event: StepEvent::Claimed.as_str(),
        };
        claimed.unpark(conn)
    }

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

    pub fn is_parked(&self) -> bool {
        self.kept().is_some_and(|kept| kept.parked)
    }

    pub fn id(&self) -> &str {
        self.kept().map_or("", |kept| kept.state.as_str())
    }

    pub fn kept_state(&self) -> Option<&str> {
        self.kept().map(|kept| kept.state.as_str())
    }

    pub fn step_word(&self) -> Option<String> {
        self.has_step().then(|| self.id().to_string())
    }

    fn is_working(&self) -> bool {
        matches!(self.step(), Some(Step::Build | Step::Test))
    }

    pub fn step(&self) -> Option<Step> {
        self.machine.state()
    }

    pub fn since(&self) -> Option<i64> {
        self.kept()
            .filter(|kept| !kept.state.is_empty())
            .map(|kept| kept.since)
    }

    pub fn forget(&self, conn: &mut Connection) -> Result<bool, Error> {
        door::Kept::forget(conn, TABLE, self.key()).map_err(Error::from)
    }

    pub fn sessions(&self, conn: &Connection) -> Vec<Record> {
        Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.key == self.key() && is_work(one))
            .collect()
    }

    pub fn starting(&self, conn: &Connection) -> Option<Record> {
        self.sessions(conn)
            .into_iter()
            .find(|one| one.state == "starting")
    }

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

    pub fn takes(&self, reg: &Registry, event: StepEvent, who: Who) -> bool {
        reg.table(TABLE)
            .is_some_and(|table| table.row(self.kept_state(), event.as_str(), who).is_some())
    }

    pub fn advance(
        &self,
        (conn, reg): (&mut Connection, &Registry),
        (event, why): (StepEvent, &str),
        who: Who,
        now: i64,
    ) -> Result<Moved, Error> {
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

    pub fn wait(&self, conn: &mut Connection, reg: &Registry, now: i64) -> Option<String> {
        let advance = self
            .machine
            .advance(StepEvent::Wait, Who::App)
            .why("its sibling is not done");
        self.send(conn, reg, advance, now)
            .ok()
            .map(|_| format!("{}: waits for its sibling", self.key()))
    }

    pub fn told(&self, conn: &Connection, state_dir: &StateDir) -> bool {
        Self::finishes(state_dir) && self.last_session(conn).is_some()
    }

    pub(crate) fn finishes(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("tickets")["finish_in_jira"]
            .as_bool()
            .unwrap_or(true)
    }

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

    pub fn on_it_before_plan(&self, conn: &Connection) -> Option<String> {
        if Reopen::delivered(conn, self) || Reopen::fixing(conn, self.key()) {
            return self.on_it_now(conn);
        }
        Claims::held(conn, self.key()).or_else(|| self.on_it_by_pr(conn))
    }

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

    pub fn on_it(&self, state_dir: &StateDir, conn: &Connection) -> Result<Option<String>, Error> {
        match Claims::held(conn, self.key()) {
            Some(line) => Ok(Some(line)),
            None => self.found(state_dir, conn, true),
        }
    }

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
            return Err(Error::Refused(line));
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
                return Ok(session.go_on(
                    &Launcher::of(state_dir, &SessionHost::new(state_dir), &HostPrograms),
                    GitCli::find().as_ref().map(|git| git as &dyn Git),
                    &text,
                )?);
            }
            Ok(session.go_on(
                &Launcher::of(state_dir, &SessionHost::new(state_dir), &HostPrograms),
                GitCli::find().as_ref().map(|git| git as &dyn Git),
                text,
            )?)
        } else {
            self.fresh_plan(state_dir, conn).map(drop)
        }
    }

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
                End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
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

    pub fn last_session(&self, conn: &Connection) -> Option<Record> {
        Record::all(conn)
            .ok()?
            .into_iter()
            .filter(|one| one.key == self.key() && one.kind.on_ticket())
            .max_by_key(|one| (one.kind == Kind::Build, one.began))
    }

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
            End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms).close(conn, &live)?;
        }
        if session.kind == Kind::Build {
            Launcher::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
                .resume_with(&session.id, input)?;
            return Ok(format!("{key}: building, session {} goes on", session.id));
        }
        let id = Self::build_from(state_dir, &session, input)?;
        Ok(format!(
            "{key}: building, session {id} goes on from {}",
            session.id
        ))
    }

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
            pass: Pass::Full,
        };
        let (Started::Started(id) | Started::Has(id)) =
            Launcher::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
                .start_from(&job, &plan.claude)?;
        Ok(id)
    }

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
            session.go_on(
                &Launcher::of(state_dir, &SessionHost::new(state_dir), &HostPrograms),
                GitCli::find().as_ref().map(|git| git as &dyn Git),
                text,
            )?;
        }
        Ok(session.id.clone())
    }
}

pub(crate) enum Hearer {
    Build(Record),
    Plan(Record),
}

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

const LATE_KIND: &str = "finish late";
const LATE_STALE: i64 = clock::DAY;
const LATE_BY: Who = Who::Check;

fn due(since: i64, now: i64, limit: i64, reported: Option<i64>) -> bool {
    let waited = uncounted::awake(since, now);
    (limit..=limit + LATE_STALE).contains(&waited) && reported != Some(since)
}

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
                if let Err(why) = End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
                    .close(conn, &session)
                {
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

#[cfg(test)]
#[path = "tests/ticket.rs"]
mod tests;
