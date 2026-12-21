use std::path::{Path, PathBuf};
use std::sync::Arc;

use prw_core::cli::{provider::Provider, Cli};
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
use prw_pr::request::PullRequest;
use prw_sessions::end::End;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::{keep, registry::Registry, store::Db, story::Story};
use prw_types::{prkey::PrKey, statedir::StateDir};
use serde_json::Value;

use crate::localwork::LocalWork;
use crate::rules::flow::OWES_FINISH;
use crate::rules::ticketrun::{
    BeginPlanGuard, BeginPlanOutcome, BuildPlan, FinishOutcome, FinishPlan, PickUp, PrFilter,
    ResumeAt, ReworkPlan, ReworkResume, RowGate, RowOwner, StartPlan, StepGate,
};
use crate::ticket::{build_it_word, merged_word, Hearer, Ticket};
use crate::{
    claims::Claims,
    ended::Ended,
    event::StepEvent,
    heard::Heard,
    left::Left,
    localwork::Launches,
    points::Story as StoryRows,
    prs::{Pr, TicketPrs},
    read::{self, Read},
    reopen::Reopen,
    step::Step,
    steps::Steps,
    who::OnTicket,
    work::Work,
    Error, WorkError,
};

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
    pub sorting: &'a crate::sorting::Sorting,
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
        version: Option<prw_types::StateVersion>,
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

    fn start_read(
        &self,
        conn: &Db,
        key: &str,
        version: Option<prw_types::StateVersion>,
        who: Who,
    ) -> Result<Begun, Error> {
        let state_dir = self.state_dir;
        let ticket = Ticket::of(conn, key);
        let pinned = ticket.pinned(version)?;
        let word = ticket.step_word();
        let you = who == Who::You;
        let prs = TicketPrs::read(conn);
        let reopen_waits =
            word.as_deref() == Some("plan") && (Reopen { state_dir, key }).waits(conn, &prs);
        let has_ended =
            you && word.is_some() && (Ended { state_dir }).of(conn, &prs, key).is_some();
        match StartPlan::step_gate(key, word.as_deref(), you, reopen_waits, has_ended) {
            StepGate::Continue => {}
            StepGate::Resume => return Ok(Begun::Resume),
            StepGate::Reopen => return Ok(Begun::Reopen),
            StepGate::Ended => return Ok(Begun::Ended),
            StepGate::Refused(line) => return Err(Error::Refused(line)),
        }
        let claim_held = Claims::held(conn, key);
        let pr_hold = ticket.pr_hold(conn);
        let teammate_pr = (OnTicket { prs: &prs, key }).teammate_pr();
        if let Some(line) = StartPlan::hold_gate(
            claim_held.as_deref(),
            pr_hold.as_deref(),
            teammate_pr.as_deref(),
        ) {
            return Err(Error::Refused(line));
        }
        let data = Read::kept(conn);
        let rows = read::all(&data);
        let row = rows.iter().find(|row| row["key"] == key);
        let owner = match row {
            None => RowOwner::Missing,
            Some(row) if row["mine"] == true => RowOwner::Mine,
            Some(_) => RowOwner::NotMine,
        };
        let in_progress = row.is_some_and(|row| row["category"] == read::PROGRESS);
        let on_origin = if owner == RowOwner::Mine && you && in_progress {
            ticket.on_origin(state_dir, self.branches)?
        } else {
            None
        };
        match StartPlan::row_gate(key, owner, you, in_progress, on_origin.as_deref()) {
            RowGate::Ok => {}
            RowGate::NotAmongYours => return Err(Error::NotAmongYours(key.to_string())),
            RowGate::Refused(line) => return Err(Error::Refused(line)),
        }
        let Some(row) = row else {
            return Err(Error::NotAmongYours(key.to_string()));
        };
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
        version: Option<prw_types::StateVersion>,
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
        let (outcome, last) = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            let has_live_session = !ticket.sessions(conn).is_empty();
            let on_it = if has_live_session {
                None
            } else {
                ticket.on_it(state_dir, conn, self.branches)?
            };
            let last = if !has_live_session && on_it.is_none() {
                ticket.last_session(conn)
            } else {
                None
            };
            let outcome = BeginPlanGuard {
                key,
                has_live_session,
                on_it: on_it.as_deref(),
                has_last: last.is_some(),
            }
            .decide();
            Ok::<_, Error>((outcome, last))
        })??;
        match (outcome, last) {
            (BeginPlanOutcome::Busy(busy), _) => Ok(busy),
            (BeginPlanOutcome::Refused(line), _) => Err(Error::Refused(line)),
            (BeginPlanOutcome::GoOnLast, Some(session)) => {
                self.go_on_in(
                    lane,
                    key,
                    &session,
                    "Go on with the plan: the ticket is yours to work on again.",
                )?;
                Ok(format!("{key}: session {} goes on", session.id))
            }
            _ => {
                let work = self.work_for_in(lane, key, row)?;
                let launcher = self.launcher();
                Ok(lane.read(|conn| work.launch_plan(&launcher, state_dir, conn, row, true))??)
            }
        }
    }

    fn work_for_in(&self, lane: &impl Lane, key: &str, row: &Value) -> Result<Work, Error> {
        if let Some(mut work) = lane.read(|conn| Work::of(conn, key))? {
            if work.ensure_folder(self.state_dir, self.git, self.branches, key)? {
                let (own, kept) = (key.to_string(), work.clone());
                lane.write(move |conn| kept.keep(conn, &own))??;
            }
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
        if PickUp::should_build_from_plan(last.kind, step) {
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
        if !session.has_conversation(Path::new(&session.folder)) {
            return self.fresh_plan_in(lane, key).map(drop);
        }
        let working =
            session.kind == Kind::Build && lane.read(|conn| Ticket::of(conn, key).is_working())?;
        let base_text;
        let body = if working {
            base_text = Ticket::with_base_line_in(
                state_dir,
                lane,
                self.git,
                &session.key.to_string(),
                text,
            );
            &base_text
        } else {
            text
        };
        match session.go_on(state_dir, self.sessions, self.programs, git, body) {
            Ok(_) | Err(prw_sessions::Error::RunsAlready(_)) => Ok(()),
            Err(why) => Err(why.into()),
        }
    }

    pub fn stop_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        key: &str,
        version: Option<prw_types::StateVersion>,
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
        lane.write(move |conn| {
            Self::each_open_pr(conn, &shared, &state_dir, &own, now, |ctx, card| {
                if PrFilter::should_stop(&card.kept().state) {
                    card.stop(ctx).or_log("stop pr");
                }
            });
        })
        .or_log("stop prs");
        Ok(format!("{key}: stopped, {ended} session(s) ended"))
    }

    fn each_open_pr(
        conn: &mut Db,
        reg: &Registry,
        state_dir: &StateDir,
        key: &str,
        now: i64,
        mut each: impl FnMut(&mut Ctx, PullRequest),
    ) {
        let mut ctx = Ctx {
            conn,
            reg,
            state_dir,
            now,
            settings: prw_core::config::Settings::of(state_dir),
            auto_work: AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: AutoBranch {
                merge: false,
                rebase: false,
            },
            pictures: prw_pr::pictureshelf::PictureShelf::new(),
        };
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
        let (was_stopped, claim_held, found_hold) = match ticket.as_ref() {
            Some(t) if Ticket::of(conn, t.as_str()).step() == Some(Step::Stopped) => {
                let claim_held = Claims::held(conn, t.as_str());
                let found_hold = if claim_held.is_none() {
                    Ticket::of(conn, t.as_str()).found(
                        self.state_dir,
                        conn,
                        &TicketPrs::read(conn),
                        self.branches,
                        false,
                    )?
                } else {
                    None
                };
                (true, claim_held, found_hold)
            }
            _ => (false, None, None),
        };
        if let Some(line) =
            ReworkPlan::guard(was_stopped, claim_held.as_deref(), found_hold.as_deref())
        {
            return Err(Error::Refused(line));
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
        let left = match ticket.as_ref() {
            Some(own) => lane.read(|conn| Ticket::of(conn, own.as_str()).left(conn))?,
            None => None,
        };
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
        let outcome = match (
            ReworkPlan::resume_step(
                key,
                session.as_ref().map(|one| one.id.as_str()),
                session.as_ref().is_some_and(|one| one.state == "ended"),
                ticket.is_some(),
            ),
            session,
            ticket.as_ref(),
        ) {
            (ReworkResume::ResumeSession(line), Some(session), _) => match session.go_on(
                self.state_dir,
                self.sessions,
                self.programs,
                self.git.ok_or(&GitError::NoGit),
                session.go_on_words(),
            ) {
                Ok(id) => Ok(format!("{key}: session {id} goes on")),
                Err(prw_sessions::Error::RunsAlready(_)) => Ok(line),
                Err(why) => Err(Error::from(why)),
            },
            (ReworkResume::AlreadyRunning(line), _, _) => Ok(line),
            (ReworkResume::FreshPlan, _, Some(ticket)) => self.fresh_plan_in(lane, ticket.as_str()),
            (ReworkResume::MissingSession(line), _, _) => Err(Error::Refused(line)),
            _ => Err(Error::Refused(format!("{key}: no build session to resume"))),
        };
        if ReworkPlan::should_rollback(was_stopped, outcome.is_err()) {
            if let Ok(stopped) = moves(StepEvent::Stop) {
                stopped.or_log("stop ticket");
            }
        }
        if let (true, Some(own)) = (was_stopped, ticket.as_ref().map(ToString::to_string)) {
            let rolled_back = outcome.is_err();
            lane.write(move |conn| {
                let ticket = Ticket::of(conn, &own);
                match left.filter(|_| rolled_back) {
                    Some(step) => ticket.keep_left(conn, step),
                    None => ticket.forget_left(conn),
                }
                .or_log("keep the step left");
            })
            .or_log("keep the step left");
        }
        outcome
    }

    pub fn resume_in(
        &self,
        reg: &Arc<Registry>,
        lane: &impl Lane,
        key: &str,
        version: Option<prw_types::StateVersion>,
        now: i64,
    ) -> Result<String, Error> {
        let (pinned, session, left, target) = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            let pinned = ticket.pinned(version)?;
            if let Some(line) = ticket.on_it(self.state_dir, conn, self.branches)? {
                return Err(Error::Refused(line));
            }
            let session = ticket.last_session(conn);
            let left = ticket.left(conn);
            let has_conversation = session
                .as_ref()
                .is_some_and(|one| one.has_conversation(Path::new(&one.folder)));
            Ok::<_, Error>((
                pinned,
                session,
                left,
                ResumeAt::step(left, has_conversation),
            ))
        })??;
        let (own, shared) = (key.to_string(), Arc::clone(reg));
        lane.write(move |conn| {
            Ticket::of(conn, &own).resume_at(conn, &shared, target, pinned, now)
        })??;
        let resumed = match &session {
            Some(session) => self
                .pick_up_in(lane, key, session)
                .map(|id| format!("{key}: resumed, session {id} goes on")),
            None => self.fresh_plan_in(lane, key),
        };
        let failed = resumed.is_err();
        let (own, shared, state_dir) = (key.to_string(), Arc::clone(reg), self.state_dir.clone());
        lane.write(move |conn| {
            let ticket = Ticket::of(conn, &own);
            if failed {
                ticket
                    .move_as(conn, &shared, StepEvent::Stop, Who::You, None, now)
                    .or_log("stop ticket");
                ticket
                    .keep_left(conn, left.unwrap_or(target))
                    .or_log("keep the step left");
            } else {
                ticket.forget_left(conn).or_log("forget the step left");
                Self::each_open_pr(conn, &shared, &state_dir, &own, now, |ctx, card| {
                    if PrFilter::should_resume(card.is_stopped(), card.left(ctx).ok().flatten()) {
                        let pr_key = card.key().to_string();
                        card.resume(ctx).or_log("resume pr");
                        PullRequest::forget_stopped(ctx, &pr_key).or_log("forget stopped pr");
                    }
                });
            }
        })
        .or_log("close the resume");
        resumed
    }

    pub(crate) fn build_input_in(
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
        let ask = BuildPlan::build_ask(build_it_word(build_cli), told);
        Ok(Ticket::with_base_line_in(
            state_dir, lane, self.git, key, &ask,
        ))
    }

    pub(crate) fn build_from(&self, plan: &Record, input: &str) -> Result<String, Error> {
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
        let ran = if Ticket::of(conn, &session.key.to_string())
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
            session.id.to_string()
        } else {
            session
                .go_on(
                    self.state_dir,
                    self.sessions,
                    self.programs,
                    self.git.ok_or(&GitError::NoGit),
                    text,
                )?
                .to_string()
        };
        Ok(Heard::Typed(ran))
    }

    fn clear_finish_note(conn: &Db, key: &str) {
        keep::Keep::on(conn)
            .note_del(OWES_FINISH, key)
            .or_log("owed finish note");
    }

    pub(crate) fn owed_finish(&self, conn: &mut Db) -> Vec<String> {
        let owed = keep::Keep::on(conn).notes(OWES_FINISH).unwrap_or_default();
        let mut lines = Vec::new();
        for (key, _) in owed {
            if FinishPlan::keep_owed(Ticket::of(conn, &key).step_word().as_deref()) {
                lines.extend(self.tell_to_finish(conn, &key));
            } else {
                Self::clear_finish_note(conn, &key);
            }
        }
        lines
    }

    pub(crate) fn tell_to_finish(&self, conn: &mut Db, key: &str) -> Option<String> {
        let ticket = Ticket::of(conn, key);
        if !ticket.told(conn, self.state_dir) {
            return None;
        }
        let read = Read::kept(conn);
        let rows = read::all(&read);
        let prs = Pr::by_ticket(conn);
        let delivered = LocalWork::delivered(self.state_dir, conn, &rows);
        let story = StoryRows::around(&rows, key, &prs).with_delivered(&delivered);
        let cli = ticket.merged_hearer(conn).map_or(Cli::Claude, Hearer::cli);
        let word = merged_word(key, &Pr::merged_number(conn, key), &story, cli);
        Some(match self.tell_merged(conn, key, &word) {
            Ok(heard) => match FinishPlan::on_heard(key, &heard) {
                FinishOutcome::Clear(line) => {
                    Self::clear_finish_note(conn, key);
                    line
                }
                FinishOutcome::Keep(line) => line,
            },
            Err(why) => FinishPlan::on_err(key, &why.to_string()),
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
