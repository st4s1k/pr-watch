use std::path::{Path, PathBuf};
use std::sync::Arc;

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
use prw_sessions::lane::{Direct, Lane};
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

#[derive(Clone)]
struct Fresh {
    pinned: Option<i64>,
    work: Work,
    row: Value,
}

enum Begun {
    Resume,
    Reopen,
    Ended,
    Fresh(Fresh),
}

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
        )
    }

    pub fn start_by(
        &self,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        version: &Value,
        who: Who<'static>,
        now: i64,
    ) -> Result<String, Error> {
        self.start_by_in(
            &Arc::new(reg.clone()),
            &Direct::on(conn),
            key,
            version,
            who,
            now,
        )
    }

    fn start_read(&self, conn: &Db, key: &str, version: &Value, who: Who) -> Result<Begun, Error> {
        let state_dir = self.state_dir;
        let ticket = Ticket::of(conn, key);
        let pinned = ticket.pinned(version)?;
        match ticket.step_word().as_deref() {
            None => {}
            Some("stopped") if who == Who::You => return Ok(Begun::Resume),
            Some("plan") if (Reopen { state_dir, key }).waits(conn, &TicketPrs::read(conn)) => {
                return Ok(Begun::Reopen)
            }
            Some(_)
                if who == Who::You
                    && (Ended { state_dir })
                        .of(conn, &TicketPrs::read(conn), key)
                        .is_some() =>
            {
                return Ok(Begun::Ended)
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
        Ok(Begun::Fresh(Fresh {
            pinned,
            work,
            row: (*row).clone(),
        }))
    }

    pub fn start_by_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        key: &str,
        version: &Value,
        who: Who<'static>,
        now: i64,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let fresh = match lane.read(|conn| self.start_read(conn, key, version, who))?? {
            Begun::Resume => return self.resume_in(reg, lane, key, version, now),
            Begun::Reopen => return (Reopen { state_dir, key }).start_in(lane, self),
            Begun::Ended => return (Ended { state_dir }).resume_in(lane, self, key),
            Begun::Fresh(fresh) => fresh,
        };
        let launching = fresh.clone();
        let (own, shared) = (key.to_string(), Arc::clone(reg));
        lane.write(move |conn| {
            Ticket::of(conn, &own).move_as(
                conn,
                &shared,
                StepEvent::Read,
                who,
                fresh.pinned,
                now,
            )?;
            fresh.work.keep(conn, &own)?;
            Left::keep_sprint(conn, &fresh.row);
            Ok::<_, Error>(())
        })??;
        let launcher = self.launcher();
        let Fresh { work, row, .. } = launching;
        match lane.read(|conn| work.launch_plan(&launcher, state_dir, conn, &row, false))? {
            Ok(said) => {
                log::action(&format!("tickets: {key} started in {}", work.repo));
                Ok(said)
            }
            Err(why) => {
                let own = key.to_string();
                lane.write(move |conn| Ticket::of(conn, &own).forget(conn).or_log("forget ticket"))
                    .or_log("forget ticket");
                Err(why.into())
            }
        }
    }

    pub fn begin_plan(&self, conn: &mut Db, key: &str, row: &Value) -> Result<String, Error> {
        self.begin_plan_in(&Direct::on(conn), key, row)
    }

    pub(crate) fn begin_plan_in(
        &self,
        lane: &impl Lane,
        key: &str,
        row: &Value,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let last = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            if !ticket.sessions(conn).is_empty() {
                return Ok(Err(format!("{key}: a session works on it")));
            }
            if let Some(line) = ticket.on_it(state_dir, conn, self.branches)? {
                return Err(Error::Refused(line));
            }
            Ok::<_, Error>(Ok(ticket.last_session(conn)))
        })??;
        let last = match last {
            Ok(last) => last,
            Err(busy) => return Ok(busy),
        };
        if let Some(session) = last {
            self.go_on_in(
                lane,
                key,
                &session,
                "Go on with the plan: the ticket is yours to work on again.",
            )?;
            return Ok(format!("{key}: session {} goes on", session.id));
        }
        let work = self.work_for_in(lane, key, row)?;
        let launcher = self.launcher();
        Ok(lane.read(|conn| work.launch_plan(&launcher, state_dir, conn, row, true))??)
    }

    fn work_for_in(&self, lane: &impl Lane, key: &str, row: &Value) -> Result<Work, Error> {
        if let Some(work) = lane.read(|conn| Work::of(conn, key))? {
            return Ok(work);
        }
        let work = lane.read(|conn| {
            Work::prepare(
                self.state_dir,
                conn,
                self.git,
                self.branches,
                self.reads,
                row,
            )
        })??;
        let (own, kept, row) = (key.to_string(), work.clone(), row.clone());
        lane.write(move |conn| {
            kept.keep(conn, &own)?;
            Left::keep_sprint(conn, &row);
            Ok::<_, Error>(())
        })??;
        Ok(work)
    }

    pub(crate) fn fresh_plan_in(&self, lane: &impl Lane, key: &str) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let row = lane
            .read(|conn| {
                let data = Read::kept(conn);
                read::all(&data)
                    .into_iter()
                    .find(|row| row["key"] == key)
                    .cloned()
            })?
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let work = self.work_for_in(lane, key, &row)?;
        let launcher = self.launcher();
        Ok(lane.read(|conn| {
            let at_plan = Ticket::of(conn, key).step() == Some(Step::Plan);
            work.launch_plan(&launcher, state_dir, conn, &row, at_plan)
        })??)
    }

    pub(crate) fn pick_up(&self, conn: &mut Db, key: &str, last: &Record) -> Result<String, Error> {
        self.pick_up_in(&Direct::on(conn), key, last)
    }

    pub(crate) fn pick_up_in(
        &self,
        lane: &impl Lane,
        key: &str,
        last: &Record,
    ) -> Result<String, Error> {
        let step = lane.read(|conn| Ticket::of(conn, key).step())?;
        if last.kind == Kind::Plan && matches!(step, Some(Step::Build | Step::Test)) {
            let input = self.build_input_in(lane, key, last)?;
            return self.build_from(last, &input);
        }
        self.go_on_in(lane, key, last, last.go_on_words())?;
        Ok(last.id.to_string())
    }

    pub(crate) fn go_on_in(
        &self,
        lane: &impl Lane,
        key: &str,
        session: &Record,
        text: &str,
    ) -> Result<(), Error> {
        let state_dir = self.state_dir;
        let git = self.git.ok_or(&GitError::NoGit);
        if session.has_conversation(Path::new(&session.folder)) {
            let working = session.kind == Kind::Build
                && lane.read(|conn| Ticket::of(conn, key).is_working())?;
            let said = if working {
                let text = Ticket::with_base_line_in(
                    state_dir,
                    lane,
                    self.git,
                    &session.key.to_string(),
                    text,
                );
                session.go_on(state_dir, self.sessions, self.programs, git, &text)
            } else {
                session.go_on(state_dir, self.sessions, self.programs, git, text)
            };
            match said {
                Ok(()) | Err(prw_sessions::Error::RunsAlready(_)) => Ok(()),
                Err(why) => Err(why.into()),
            }
        } else {
            self.fresh_plan_in(lane, key).map(drop)
        }
    }

    pub fn stop_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        key: &str,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let pinned = lane.read(|conn| Ticket::of(conn, key).pinned(version))??;
        let (own, shared) = (key.to_string(), Arc::clone(reg));
        lane.write(move |conn| {
            Ticket::of(conn, &own).move_as(conn, &shared, StepEvent::Stop, Who::You, pinned, now)
        })??;
        let end = End::of(self.state_dir, self.sessions, self.programs);
        let ended = lane
            .read(|conn| Ticket::of(conn, key).sessions(conn))?
            .iter()
            .filter(|session| end.close_in(lane, session).is_ok())
            .count();
        let (own, shared, state_dir) = (key.to_string(), Arc::clone(reg), self.state_dir.clone());
        lane.write(move |conn| Self::stop_prs(conn, &shared, &state_dir, &own, now))
            .or_log("stop prs");
        Ok(format!("{key}: stopped, {ended} session(s) ended"))
    }

    fn stop_prs(conn: &mut Db, reg: &Registry, state_dir: &StateDir, key: &str, now: i64) {
        Self::each_open_pr(conn, reg, state_dir, key, now, |ctx, card| {
            if card.kept().state == PrState::Reworking.id() {
                card.stop(ctx).or_log("stop pr");
            }
        });
    }

    fn each_open_pr(
        conn: &mut Db,
        reg: &Registry,
        state_dir: &StateDir,
        key: &str,
        now: i64,
        mut each: impl FnMut(&mut Ctx, PullRequest),
    ) {
        let mut ctx = Self::pr_ctx(state_dir, reg, conn, now);
        let by_ticket = Pr::by_ticket(ctx.conn);
        let Some(prs) = by_ticket.get(key) else {
            return;
        };
        for pr in prs.iter().filter(|one| one.open()) {
            if let Ok(Some(card)) = PullRequest::read(&ctx, &pr.key()) {
                each(&mut ctx, card);
            }
        }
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

    fn rework_read(
        &self,
        conn: &Db,
        key: &str,
    ) -> Result<(Option<prw_types::TicketKey>, Option<Record>, bool), Error> {
        let ticket = keep::Keep::on(conn)
            .picture(PR, key)
            .ok()
            .flatten()
            .and_then(|facts| serde_json::from_str::<Picture>(&facts).ok())
            .and_then(|picture| picture.ticket);
        let session = Self::rework_session(conn, key, ticket.as_ref())?;
        let was_stopped = ticket
            .as_ref()
            .is_some_and(|t| Ticket::of(conn, t.as_str()).step() == Some(Step::Stopped));
        if let (true, Some(t)) = (was_stopped, ticket.as_ref()) {
            if let Some(line) = Claims::held(conn, t.as_str()) {
                return Err(Error::Refused(line));
            }
            if let Some(line) = Ticket::of(conn, t.as_str()).found(
                self.state_dir,
                conn,
                &TicketPrs::read(conn),
                self.branches,
                false,
            )? {
                return Err(Error::Refused(line));
            }
        }
        Ok((ticket, session, was_stopped))
    }

    pub fn resume_rework_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        let (ticket, session, was_stopped) = lane.read(|conn| self.rework_read(conn, key))??;
        let moves = |event: StepEvent| {
            let (own, shared) = (ticket.as_ref().map(ToString::to_string), Arc::clone(reg));
            lane.write(move |conn| match own {
                Some(own) => Ticket::of(conn, &own)
                    .move_as(conn, &shared, event, Who::You, None, now)
                    .map(drop),
                None => Ok(()),
            })
        };
        if was_stopped {
            moves(StepEvent::ChangeAsked)??;
        }
        let outcome = if let Some(session) = session {
            if session.state == "ended" {
                match session.go_on(
                    self.state_dir,
                    self.sessions,
                    self.programs,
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
            self.fresh_plan_in(lane, t.as_str())
        } else {
            Err(Error::Refused(format!("{key}: no build session to resume")))
        };
        if was_stopped && outcome.is_err() {
            if let Ok(stopped) = moves(StepEvent::Stop) {
                stopped.or_log("stop ticket");
            }
        }
        outcome
    }

    pub fn resume_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        key: &str,
        version: &Value,
        now: i64,
    ) -> Result<String, Error> {
        let (pinned, session) = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            let pinned = ticket.pinned(version)?;
            if let Some(line) = ticket.on_it(self.state_dir, conn, self.branches)? {
                return Err(Error::Refused(line));
            }
            Ok::<_, Error>((pinned, ticket.last_session(conn)))
        })??;
        let (own, shared) = (key.to_string(), Arc::clone(reg));
        lane.write(move |conn| {
            Ticket::of(conn, &own).move_as(conn, &shared, StepEvent::Resume, Who::You, pinned, now)
        })??;
        let resumed = match &session {
            Some(session) => self
                .go_on_in(lane, key, session, session.go_on_words())
                .map(|()| format!("{key}: resumed, session {} goes on", session.id)),
            None => self.fresh_plan_in(lane, key),
        };
        let failed = resumed.is_err();
        let (own, shared, state_dir) = (key.to_string(), Arc::clone(reg), self.state_dir.clone());
        lane.write(move |conn| {
            if failed {
                Ticket::of(conn, &own)
                    .move_as(conn, &shared, StepEvent::Stop, Who::You, None, now)
                    .or_log("stop ticket");
            } else {
                Self::resume_prs(conn, &shared, &state_dir, &own, now);
            }
        })
        .or_log("close the resume");
        resumed
    }

    fn resume_prs(conn: &mut Db, reg: &Registry, state_dir: &StateDir, key: &str, now: i64) {
        Self::each_open_pr(conn, reg, state_dir, key, now, |ctx, card| {
            if card.is_stopped() && card.left(ctx).ok().flatten() == Some(PrState::Reworking) {
                let pr_key = card.key().to_string();
                card.resume(ctx).or_log("resume pr");
                PullRequest::forget_stopped(ctx, &pr_key).or_log("forget stopped pr");
            }
        });
    }

    pub fn build_session(&self, conn: &mut Db, key: &str) -> Result<String, Error> {
        self.build_session_in(&Direct::on(conn), key)
    }

    pub fn build_session_in(&self, lane: &impl Lane, key: &str) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let Some(session) = lane.read(|conn| Ticket::of(conn, key).last_session(conn))? else {
            return Ok(format!(
                "{key}: building; no session of PR Watch's is on it to go on"
            ));
        };
        let input = self.build_input_in(lane, key, &session)?;
        let input = input.as_str();
        let end = End::of(state_dir, self.sessions, self.programs);
        for live in lane.read(|conn| Ticket::of(conn, key).sessions(conn))? {
            end.close_in(lane, &live)?;
        }
        if session.kind == Kind::Build {
            Launcher::resume_only(state_dir, self.sessions, self.programs, &session.id, input)?;
            return Ok(format!("{key}: building, session {} goes on", session.id));
        }
        let id = self.build_from(&session, input)?;
        Ok(format!(
            "{key}: building, session {id} goes on from {}",
            session.id
        ))
    }

    fn build_input_in(
        &self,
        lane: &impl Lane,
        key: &str,
        session: &Record,
    ) -> Result<String, prw_sessions::Error> {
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
        let told = lane.read(|conn| Steps::of(state_dir, conn, key).told())?;
        let ask: Vec<String> = std::iter::once(build_it_word(build_cli))
            .chain(told)
            .collect();
        Ok(Ticket::with_base_line_in(
            state_dir,
            lane,
            self.git,
            key,
            &ask.join("\n"),
        ))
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

    pub fn tell(&self, conn: &Db, key: &str, text: &str) -> Result<Heard, Error> {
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
