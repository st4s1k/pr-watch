use std::path::{Path, PathBuf};

use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_core::{log, GitError};
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr as PrState;
use prw_pr::request::PullRequest;
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::story::Story;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::claims::Claims;
use crate::ended::Ended;
use crate::event::StepEvent;
use crate::heard::Heard;
use crate::left::Left;
use crate::localwork::Launches;
use crate::points::Story as StoryRows;
use crate::prs::{Pr, TicketPrs};
use crate::read::{self, Read};
use crate::reopen::Reopen;
use crate::step::Step;
use crate::steps::Steps;
use crate::ticket::{build_it_word, merged_word, Hearer, Ticket};
use crate::who::OnTicket;
use crate::work::Work;
use crate::{Error, WorkError};

const OWES_FINISH: &str = "owes-finish";

pub struct TicketRun<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
    pub reads: Option<&'a dyn GitHost>,
}

impl TicketRun<'_> {
    pub(crate) fn claims(&self) -> Claims<'_> {
        Claims { run: self }
    }

    pub(crate) fn launcher(&self) -> Launcher<'_> {
        Launcher::of(
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            self.jira,
        )
    }

    pub fn start(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        self.start_by(reg, conn, key, version, Who::You, now)
    }

    pub fn start_by(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        version: &Value,
        who: Who,
        now: i64,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let ticket = Ticket::of(conn, key);
        let pinned = ticket.pinned(version)?;
        match ticket.step_word().as_deref() {
            None => {}
            Some("stopped") if who == Who::You => return self.resume(reg, conn, key, version, now),
            Some("plan") if (Reopen { state_dir, key }).waits(conn, &TicketPrs::read(conn)) => {
                return (Reopen { state_dir, key }).start(conn, self)
            }
            Some(_)
                if who == Who::You
                    && (Ended { state_dir })
                        .of(conn, &TicketPrs::read(conn), key)
                        .is_some() =>
            {
                return (Ended { state_dir }).resume(conn, self, key)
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
        if let Some(line) = ticket.pr_hold(conn) {
            return Err(Error::Refused(line));
        }
        let prs = TicketPrs::read(conn);
        if let Some(line) = (OnTicket { prs: &prs, key }).teammate_pr() {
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
            if let Some(line) = ticket.on_origin(state_dir, self.branches)? {
                return Err(Error::Refused(line));
            }
        }
        let work = Work::prepare(state_dir, conn, self.git, self.branches, self.reads, row)?;
        ticket.move_as(conn, reg, StepEvent::Read, who, pinned, now)?;
        work.keep(conn, key)?;
        Left::keep_sprint(conn, row);
        let launcher = self.launcher();
        match work.launch_plan(&launcher, state_dir, conn, row, false) {
            Ok(said) => {
                log::action(&format!("tickets: {key} started in {}", work.repo));
                Ok(said)
            }
            Err(why) => {
                ticket.forget(conn).or_log("forget ticket");
                Err(why.into())
            }
        }
    }

    pub fn begin_plan(&self, conn: &mut Db, key: &str, row: &Value) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let ticket = Ticket::of(conn, key);
        if !ticket.sessions(conn).is_empty() {
            return Ok(format!("{key}: a session works on it"));
        }
        if let Some(line) = ticket.on_it(state_dir, conn, self.branches)? {
            return Err(Error::Refused(line));
        }
        if let Some(session) = ticket.last_session(conn) {
            self.go_on(
                conn,
                &ticket,
                &session,
                "Go on with the plan: the ticket is yours to work on again.",
            )?;
            return Ok(format!("{key}: session {} goes on", session.id));
        }
        let work = self.work_for(conn, key, row)?;
        let launcher = self.launcher();
        Ok(work.launch_plan(&launcher, state_dir, conn, row, true)?)
    }

    fn work_for(&self, conn: &mut Db, key: &str, row: &Value) -> Result<Work, Error> {
        if let Some(work) = Work::of(conn, key) {
            return Ok(work);
        }
        let work = Work::prepare(
            self.state_dir,
            conn,
            self.git,
            self.branches,
            self.reads,
            row,
        )?;
        work.keep(conn, key)?;
        Left::keep_sprint(conn, row);
        Ok(work)
    }

    pub(crate) fn fresh_plan(&self, conn: &mut Db, key: &str) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let data = Read::kept(conn);
        let row = read::all(&data)
            .into_iter()
            .find(|row| row["key"] == key)
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let work = self.work_for(conn, key, row)?;
        let at_plan = Ticket::of(conn, key).step() == Some(Step::Plan);
        let launcher = self.launcher();
        Ok(work.launch_plan(&launcher, state_dir, conn, row, at_plan)?)
    }

    pub(crate) fn pick_up(&self, conn: &mut Db, key: &str, last: &Record) -> Result<String, Error> {
        let ticket = Ticket::of(conn, key);
        if last.kind == Kind::Plan && matches!(ticket.step(), Some(Step::Build | Step::Test)) {
            let input = self.build_input(conn, key, last);
            return self.build_from(last, &input);
        }
        self.go_on(conn, &ticket, last, last.go_on_words())?;
        Ok(last.id.to_string())
    }

    pub(crate) fn go_on(
        &self,
        conn: &mut Db,
        ticket: &Ticket,
        session: &Record,
        text: &str,
    ) -> Result<(), Error> {
        let state_dir = self.state_dir;
        let git = self.git.ok_or(&GitError::NoGit);
        if session.has_conversation(Path::new(&session.folder)) {
            let said = if session.kind == Kind::Build && ticket.is_working() {
                let text = Ticket::with_base_line(
                    state_dir,
                    conn,
                    self.git,
                    &session.key.to_string(),
                    text,
                );
                session.go_on(
                    state_dir,
                    self.sessions,
                    self.programs,
                    self.jira,
                    git,
                    &text,
                )
            } else {
                session.go_on(
                    state_dir,
                    self.sessions,
                    self.programs,
                    self.jira,
                    git,
                    text,
                )
            };
            match said {
                Ok(()) | Err(prw_sessions::Error::RunsAlready(_)) => Ok(()),
                Err(why) => Err(why.into()),
            }
        } else {
            self.fresh_plan(conn, ticket.key()).map(drop)
        }
    }

    pub fn stop(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let ticket = Ticket::of(conn, key);
        let pinned = ticket.pinned(version)?;
        ticket.move_as(conn, reg, StepEvent::Stop, Who::You, pinned, now)?;
        let ended: Vec<String> = ticket
            .sessions(conn)
            .iter()
            .filter_map(|session| {
                End::of(self.state_dir, self.sessions, self.programs, self.jira)
                    .close(conn, session)
                    .ok()
                    .map(|()| session.id.to_string())
            })
            .collect();
        let mut ctx = Self::pr_ctx(self.state_dir, reg, conn, now);
        if let Some(prs) = Pr::by_ticket(ctx.conn).get(key) {
            for pr in prs.iter().filter(|one| one.open()) {
                if let Ok(Some(card)) = PullRequest::read(&ctx, &pr.key()) {
                    if card.kept().state == PrState::Reworking.id() {
                        card.stop(&mut ctx).or_log("stop pr");
                    }
                }
            }
        }
        Ok(format!("{key}: stopped, {} session(s) ended", ended.len()))
    }

    fn pr_ctx<'a>(
        state_dir: &'a StateDir,
        reg: &'a Registry,
        conn: &'a mut Db,
        now: i64,
    ) -> Ctx<'a> {
        Ctx {
            conn,
            reg,
            state_dir,
            now,
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
        }
    }

    fn rework_session(
        conn: &Db,
        key: &str,
        ticket: Option<&prw_types::TicketKey>,
    ) -> Result<Option<Record>, Error> {
        if let Some(session) = Record::last_of_pr(conn, key, Kind::Build)? {
            return Ok(Some(session));
        }
        let Some(ticket) = ticket else {
            return Ok(None);
        };
        if let Some(repo) = PrKey::repo_of(key).and_then(|repo| repo.parse().ok()) {
            if let Some(session) =
                Record::of_key(conn, &prw_sessions::SessionKey::part(ticket.clone(), repo))
                    .ok()
                    .flatten()
            {
                return Ok(Some(session));
            }
        }
        Ok(Record::of_ticket(conn, ticket).ok().flatten())
    }

    pub fn resume_rework(&self, ctx: &mut Ctx, key: &str) -> Result<String, Error> {
        let ticket = keep::Keep::on(ctx.conn)
            .picture(PR, key)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
            .and_then(|picture| picture.ticket);
        let session = Self::rework_session(ctx.conn, key, ticket.as_ref())?;
        let was_stopped = ticket
            .as_ref()
            .is_some_and(|t| Ticket::of(ctx.conn, t.as_str()).step() == Some(Step::Stopped));
        if let (true, Some(t)) = (was_stopped, ticket.as_ref()) {
            if let Some(line) = Claims::held(ctx.conn, t.as_str()) {
                return Err(Error::Refused(line));
            }
            if let Some(line) = Ticket::of(ctx.conn, t.as_str()).found(
                self.state_dir,
                ctx.conn,
                &TicketPrs::read(ctx.conn),
                self.branches,
                false,
            )? {
                return Err(Error::Refused(line));
            }
            Ticket::of(ctx.conn, t.as_str()).move_as(
                ctx.conn,
                ctx.reg,
                StepEvent::ChangeAsked,
                Who::You,
                None,
                ctx.now,
            )?;
        }
        let outcome = if let Some(session) = session {
            if session.state == "ended" {
                match session.go_on(
                    self.state_dir,
                    self.sessions,
                    self.programs,
                    self.jira,
                    self.git.ok_or(&GitError::NoGit),
                    session.go_on_words(),
                ) {
                    Ok(()) | Err(prw_sessions::Error::RunsAlready(_)) => {
                        Ok(format!("{key}: session {} goes on", session.id))
                    }
                    Err(why) => Err(Error::from(why)),
                }
            } else {
                Ok(format!("{key}: session {} goes on", session.id))
            }
        } else if let Some(t) = ticket.as_ref() {
            self.fresh_plan(ctx.conn, t.as_str())
        } else {
            Err(Error::Refused(format!("{key}: no build session to resume")))
        };
        if let (true, true, Some(t)) = (was_stopped, outcome.is_err(), ticket.as_ref()) {
            Ticket::of(ctx.conn, t.as_str())
                .move_as(ctx.conn, ctx.reg, StepEvent::Stop, Who::You, None, ctx.now)
                .or_log("stop ticket");
        }
        outcome
    }

    pub fn resume(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let ticket = Ticket::of(conn, key);
        let pinned = ticket.pinned(version)?;
        let session = ticket.last_session(conn);
        if let Some(line) = ticket.on_it(self.state_dir, conn, self.branches)? {
            return Err(Error::Refused(line));
        }
        ticket.move_as(conn, reg, StepEvent::Resume, Who::You, pinned, now)?;
        let resumed = match &session {
            Some(session) => self
                .go_on(conn, &ticket, session, session.go_on_words())
                .map(|()| format!("{key}: resumed, session {} goes on", session.id)),
            None => self.fresh_plan(conn, key),
        };
        if resumed.is_err() {
            Ticket::of(conn, key)
                .move_as(conn, reg, StepEvent::Stop, Who::You, None, now)
                .or_log("stop ticket");
        } else {
            let mut ctx = Self::pr_ctx(self.state_dir, reg, conn, now);
            if let Some(prs) = Pr::by_ticket(ctx.conn).get(key) {
                for pr in prs.iter().filter(|one| one.open()) {
                    let pr_key = pr.key();
                    if let Ok(Some(card)) = PullRequest::read(&ctx, &pr_key) {
                        if card.is_stopped()
                            && card.left(&ctx).ok().flatten() == Some(PrState::Reworking)
                        {
                            card.resume(&mut ctx).or_log("resume pr");
                            PullRequest::forget_stopped(&mut ctx, &pr_key)
                                .or_log("forget stopped pr");
                        }
                    }
                }
            }
        }
        resumed
    }

    pub fn build_session(&self, conn: &mut Db, key: &str) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let ticket = Ticket::of(conn, key);
        let Some(session) = ticket.last_session(conn) else {
            return Ok(format!(
                "{key}: building; no session of PR Watch's is on it to go on"
            ));
        };
        let input = self.build_input(conn, key, &session);
        let input = input.as_str();
        for live in ticket.sessions(conn) {
            End::of(state_dir, self.sessions, self.programs, self.jira).close(conn, &live)?;
        }
        if session.kind == Kind::Build {
            Launcher::resume_only(
                state_dir,
                self.sessions,
                self.programs,
                self.jira,
                &session.id,
                input,
            )?;
            return Ok(format!("{key}: building, session {} goes on", session.id));
        }
        let id = self.build_from(&session, input)?;
        Ok(format!(
            "{key}: building, session {id} goes on from {}",
            session.id
        ))
    }

    fn build_input(&self, conn: &mut Db, key: &str, session: &Record) -> String {
        let state_dir = self.state_dir;
        let build_cli = if session.kind == Kind::Build {
            session.cli
        } else {
            prw_core::cli::pick::Pick::for_state(
                state_dir,
                &prw_core::config::Settings::of(state_dir),
                Kind::Build,
            )
            .cli
        };
        let ask: Vec<String> = std::iter::once(build_it_word(build_cli))
            .chain(Steps::of(state_dir, conn, key).told())
            .collect();
        Ticket::with_base_line(state_dir, conn, self.git, key, &ask.join("\n"))
    }

    fn build_from(&self, plan: &Record, input: &str) -> Result<String, Error> {
        let key = plan.key.to_string();
        let job = Job {
            kind: Kind::Build,
            repo: plan.repo(),
            pr: "",
            ticket: &key,
            folder: Some(plan.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(PathBuf::from),
            input,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        let (Started::Started(id) | Started::Has(id)) = self
            .launcher()
            .start_from(&job, plan.conversation.as_ref())?;
        Ok(id.to_string())
    }

    pub fn tell(&self, conn: &mut Db, key: &str, text: &str) -> Result<Heard, Error> {
        let ticket = Ticket::of(conn, key);
        let session = ticket
            .last_session(conn)
            .or_else(|| {
                let parsed: prw_types::TicketKey = key.parse().ok()?;
                Ticket::of(conn, Story::of(conn, &parsed).key.as_str()).last_session(conn)
            })
            .ok_or_else(|| Error::Refused(format!("{key} has no session")))?;
        self.tell_session(conn, &session, text)
    }

    pub fn tell_merged(&self, conn: &mut Db, key: &str, text: &str) -> Result<Heard, Error> {
        let ticket = Ticket::of(conn, key);
        match ticket
            .merged_hearer(conn)
            .ok_or_else(|| Error::Refused(format!("{key} has no session")))?
        {
            Hearer::Build(build) => self.tell_session(conn, &build, text),
            Hearer::Plan(plan) => {
                let text = prw_sessions::story::StoryLine::of(self.state_dir).added(&plan, text);
                self.build_from(&plan, &text).map(Heard::Typed)
            }
        }
    }

    pub(crate) fn tell_session(
        &self,
        conn: &Db,
        session: &Record,
        text: &str,
    ) -> Result<Heard, Error> {
        let text = &prw_sessions::story::StoryLine::of(self.state_dir).added(session, text);
        if Ticket::of(conn, &session.key.to_string())
            .sessions(conn)
            .iter()
            .any(|one| one.id == session.id)
        {
            let host = session
                .host
                .as_ref()
                .ok_or_else(|| Error::Stored(format!("{} has no valid host", session.id)))?;
            let sent = Sender::new(self.state_dir, self.sessions).to_host(host, text)?;
            if let Sent::NotNow(wait) = sent {
                return Ok(Heard::Waits(session.id.to_string(), wait));
            }
        } else {
            session.go_on(
                self.state_dir,
                self.sessions,
                self.programs,
                self.jira,
                self.git.ok_or(&GitError::NoGit),
                text,
            )?;
        }
        Ok(Heard::Typed(session.id.to_string()))
    }

    pub(crate) fn owed_finish(&self, conn: &mut Db) -> Vec<String> {
        let owed = keep::Keep::on(conn).notes(OWES_FINISH).unwrap_or_default();
        let mut lines = Vec::new();
        for (key, _) in owed {
            if Ticket::of(conn, &key).step_word().as_deref() == Some("finishing") {
                lines.extend(self.tell_to_finish(conn, &key));
            } else {
                keep::Keep::on(conn)
                    .note_del(OWES_FINISH, &key)
                    .or_log("owed finish note");
            }
        }
        lines
    }

    pub(crate) fn tell_to_finish(&self, conn: &mut Db, key: &str) -> Option<String> {
        if !Ticket::of(conn, key).told(conn, self.state_dir) {
            return None;
        }
        let read = Read::kept(conn);
        let rows = read::all(&read);
        let prs = Pr::by_ticket(conn);
        let story = StoryRows::around(&rows, key, &prs);
        let ticket = Ticket::of(conn, key);
        let cli = ticket.merged_hearer(conn).map_or(Cli::Claude, Hearer::cli);
        let word = merged_word(key, &Pr::merged_number(conn, key), &story, cli);
        Some(match self.tell_merged(conn, key, &word) {
            Ok(Heard::Typed(id)) => {
                keep::Keep::on(conn)
                    .note_del(OWES_FINISH, key)
                    .or_log("owed finish note");
                format!("{key}: finishing: session {id} told")
            }
            Ok(Heard::Waits(id, wait)) => {
                keep::Keep::on(conn)
                    .note_put(OWES_FINISH, key, "1")
                    .or_log("owed finish note");
                format!("{key}: finishing: session {id} {wait}, told after")
            }
            Err(why) => format!("{key}: the session was not told: {why}"),
        })
    }
}

impl Launches for TicketRun<'_> {
    fn launch(
        &self,
        work: &Work,
        state_dir: &StateDir,
        row: &Value,
        hand: &str,
        merged: &[String],
    ) -> Result<String, WorkError> {
        work.launch_local(&self.launcher(), state_dir, row, hand, merged)
    }
}

#[cfg(test)]
#[path = "tests/ticketrun.rs"]
mod tests;
