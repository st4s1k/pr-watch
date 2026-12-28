use std::path::{Path, PathBuf};
use std::sync::Arc;

use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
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
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::end::End;
use prw_sessions::handover::Handover;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::{Job, Pass};
use prw_sessions::record::Record;
use prw_sessions::sender::{Sender, Sent};
use prw_store::{keep, registry::Registry, store::Db};
use prw_types::{prkey::PrKey, statedir::StateDir, SessionId};
use serde_json::Value;

use crate::rules::owedword::OwedWord;
use crate::rules::ticketrun::{
    BeginPlanGuard, BeginPlanOutcome, BuildPlan, PickUp, PrFilter, ResumeAt, ReworkPlan,
    ReworkResume, RowGate, RowOwner, StartPlan, StepGate,
};
use crate::sorting::Sorting;
use crate::ticket::{build_it_word, Hearer, Ticket};
use crate::{
    claims::Claims,
    ended::Ended,
    event::StepEvent,
    heard::Heard,
    left::Left,
    localwork::Launches,
    prs::{Pr, TicketPrs},
    read::{self, Read},
    reopen::Reopen,
    step::Step,
    steps::Steps,
    who::OnTicket,
    work::Work,
    Error, WorkError,
};

pub(crate) const YOURS_AGAIN: &str = "Go on with the plan: the ticket is yours to work on again.";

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
    pub sorting: &'a Sorting,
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
            you && word.is_some() && (Ended { state_dir }).manual_of(conn, &prs, key).is_some();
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
        let Fresh { mut work, row, .. } = launching;
        let started = match self.folder_stands_in(lane, key, &mut work) {
            Ok(()) => lane
                .read(|conn| work.launch_plan(&launcher, state_dir, conn, &row, false))?
                .map_err(Error::from),
            Err(why) => Err(why),
        };
        match started {
            Ok(said) => {
                log::action(&format!("tickets: {key} started in {}", work.repo));
                Ok(said)
            }
            Err(why) => {
                let own = key.to_string();
                lane.write(move |conn| Ticket::of(conn, &own).forget(conn).or_log("forget ticket"))
                    .or_log("forget ticket");
                Err(why)
            }
        }
    }

    fn folder_stands_in(&self, lane: &impl Lane, key: &str, work: &mut Work) -> Result<(), Error> {
        let made = lane.read(|conn| {
            work.ensure_folder(self.state_dir, conn, self.git, self.branches, key)
        })??;
        if made {
            let (own, kept) = (key.to_string(), work.clone());
            lane.write(move |conn| kept.keep(conn, &own))??;
        }
        Ok(())
    }
    pub(crate) fn begin_plan_in(
        &self,
        lane: &impl Lane,
        key: &str,
        row: &Value,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let (outcome, session) = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            let live = ticket.sessions(conn)?.pop();
            let on_it = if live.is_some() {
                None
            } else {
                ticket.on_it(state_dir, conn, self.branches)?
            };
            let last = if live.is_none() && on_it.is_none() {
                ticket.last_session(conn)?
            } else {
                None
            };
            let outcome = BeginPlanGuard {
                has_live_session: live.is_some(),
                on_it: on_it.as_deref(),
                has_last: last.is_some(),
            }
            .decide();
            Ok::<_, Error>((outcome, live.or(last)))
        })??;
        match (outcome, session) {
            (BeginPlanOutcome::Refused(line), _) => Err(Error::Refused(line)),
            (BeginPlanOutcome::TellLive, Some(session)) => {
                let heard = lane.read(|conn| self.tell_session(conn, &session, YOURS_AGAIN))??;
                match &heard {
                    Heard::Typed(id) => Ok(format!("{key}: session {id} goes on")),
                    Heard::Waits(..) => {
                        let (own, word) = (key.to_string(), OwedWord::PlanAgain);
                        lane.write(move |conn| {
                            keep::Keep::on(conn).note_put(word.note(), &own, "1")
                        })??;
                        Ok(word.on_heard(key, &heard).line())
                    }
                }
            }
            (BeginPlanOutcome::GoOnLast, Some(session)) => {
                let id = self.go_on_in(lane, key, &session, YOURS_AGAIN)?;
                let prior = session.id;
                let active = id.clone();
                lane.write(move |conn| {
                    Record::set_restarted(conn, &prior, false)?;
                    if active != prior {
                        Record::set_restarted(conn, &active, false)?;
                    }
                    Ok::<_, Error>(())
                })??;
                Ok(format!("{key}: session {id} goes on"))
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
            self.folder_stands_in(lane, key, &mut work)?;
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
        Ok(crate::work::started(
            self.fresh_plan_started_in(lane, key)?,
            key,
        ))
    }

    pub(crate) fn fresh_plan_started_in(
        &self,
        lane: &impl Lane,
        key: &str,
    ) -> Result<Started, Error> {
        self.fresh_started_in(lane, key, None)
    }

    fn fresh_started_in(
        &self,
        lane: &impl Lane,
        key: &str,
        forced: Option<Kind>,
    ) -> Result<Started, Error> {
        let state_dir = self.state_dir;
        let row = lane
            .read(|conn| {
                let data = Read::kept(conn);
                read::all(&data)
                    .into_iter()
                    .find(|r| r["key"] == key)
                    .cloned()
            })?
            .ok_or_else(|| Error::NotAmongYours(key.to_string()))?;
        let work = self.work_for_in(lane, key, &row)?;
        let step = lane.read(|conn| Ticket::of(conn, key).step())?;
        if forced.unwrap_or_else(|| PickUp::fresh_kind(step)) == Kind::Build {
            let cli = Pick::for_state(state_dir, &Settings::of(state_dir), Kind::Build).cli;
            let input = self.build_ask_in(lane, key, cli)?;
            return Ok(work.launch_build(&self.launcher(), key, &input)?);
        }
        let launcher = self.launcher();
        Ok(lane.read(|conn| {
            work.launch_plan_started(&launcher, state_dir, conn, &row, step == Some(Step::Plan))
        })??)
    }

    pub(crate) fn pick_up(
        &self,
        conn: &mut Db,
        key: &str,
        last: &Record,
    ) -> Result<SessionId, Error> {
        self.pick_up_in(&Direct::on(conn), key, last)
    }

    pub(crate) fn pick_up_in(
        &self,
        lane: &impl Lane,
        key: &str,
        last: &Record,
    ) -> Result<SessionId, Error> {
        let step = lane.read(|conn| Ticket::of(conn, key).step())?;
        if PickUp::should_build_from_plan(last.kind, step) {
            let input = self.build_input_in(lane, key, last)?;
            return self.build_from(last, &input);
        }
        self.go_on_in(lane, key, last, last.go_on_words())
    }

    pub(crate) fn go_on_in(
        &self,
        lane: &impl Lane,
        key: &str,
        session: &Record,
        text: &str,
    ) -> Result<SessionId, Error> {
        let state_dir = self.state_dir;
        let git = self.git.ok_or(&GitError::NoGit);
        let now = prw_types::clock::now();
        let start_fresh = !session.has_conversation(Path::new(&session.folder))
            || lane.read(|conn| {
                Handover::should_start_fresh_on_resume(conn, state_dir, session, now)
            })?;
        if start_fresh {
            let forced = (session.kind == Kind::Build).then_some(Kind::Build);
            let (Started::Started(id) | Started::Has(id)) =
                self.fresh_started_in(lane, key, forced)?;
            return Ok(id);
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
            Ok(id) => Ok(id),
            Err(prw_sessions::Error::RunsAlready(_)) => Ok(session.id.clone()),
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
        let (pinned, seen) = lane.read(|conn| {
            let ticket = Ticket::of(conn, key);
            Ok::<_, Error>((ticket.pinned(version)?, ticket.sessions(conn)?))
        })??;
        let (own, shared) = (key.to_string(), Arc::clone(reg));
        lane.write(move |conn| {
            Ticket::of(conn, &own).move_as(conn, &shared, StepEvent::Stop, Who::You, pinned, now)
        })??;
        let end = End::of(self.state_dir, self.sessions, self.programs);
        let live = lane
            .read(|conn| Ticket::of(conn, key).sessions(conn))
            .map_err(Error::from)
            .flatten()
            .unwrap_or_else(|why| {
                log::action(&format!(
                    "tickets: {key}: stopped, only the sessions seen before are ended: {why}"
                ));
                seen
            });
        let ended = live
            .iter()
            .filter(|session| end.close_in(lane, session).is_ok())
            .count();
        let (own, shared, state_dir) = (key.to_string(), Arc::clone(reg), self.state_dir.clone());
        lane.write(move |conn| {
            Pr::each_open(conn, &shared, &state_dir, &own, now, |ctx, card| {
                if PrFilter::should_stop(&card.kept().state) {
                    card.stop(ctx).or_log("stop pr");
                }
            });
        })
        .or_log("stop prs");
        Ok(format!("{key}: stopped, {ended} session(s) ended"))
    }

    fn rework_session(
        conn: &Db,
        key: &str,
        ticket: Option<&prw_types::TicketKey>,
    ) -> Result<Option<Record>, Error> {
        if let Some(session) =
            Record::last_of_pr(conn, key, Kind::Build).map_err(Error::SessionsUnread)?
        {
            return Ok(Some(session));
        }
        let Some(ticket) = ticket else {
            return Ok(None);
        };
        if let Some(repo) = PrKey::repo_of(key).and_then(|repo| repo.parse().ok()) {
            if let Some(session) =
                Record::of_key(conn, &prw_sessions::SessionKey::part(ticket.clone(), repo))
                    .map_err(Error::SessionsUnread)?
            {
                return Ok(Some(session));
            }
        }
        Record::of_ticket(conn, ticket).map_err(Error::SessionsUnread)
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
        if was_stopped && outcome.is_err() {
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
            let session = ticket.last_session(conn)?;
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
                Pr::each_open(conn, &shared, &state_dir, &own, now, |ctx, card| {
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

    fn build_ask_in(
        &self,
        lane: &impl Lane,
        key: &str,
        build_cli: prw_core::cli::Cli,
    ) -> Result<String, prw_sessions::Error> {
        let state_dir = self.state_dir;
        let told = lane.read(|conn| Steps::of(state_dir, conn, key).told())?;
        let ask = BuildPlan::build_ask(build_it_word(build_cli), told);
        Ok(Ticket::with_base_line_in(
            state_dir, lane, self.git, key, &ask,
        ))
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
            Pick::for_state(state_dir, &Settings::of(state_dir), Kind::Build).cli
        };
        self.build_ask_in(lane, key, build_cli)
    }

    pub(crate) fn build_from(&self, plan: &Record, input: &str) -> Result<SessionId, Error> {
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
        Ok(id)
    }

    pub fn tell(&self, conn: &Db, key: &str, text: &str) -> Result<Heard, Error> {
        let session = Ticket::of(conn, key)
            .hearer(conn)?
            .ok_or_else(|| Error::Refused(format!("{key} has no session")))?;
        self.tell_session(conn, &session, text)
    }

    pub fn tell_merged(&self, conn: &Db, key: &str, text: &str) -> Result<Heard, Error> {
        let hearer = Ticket::of(conn, key)
            .merged_hearer(conn)?
            .ok_or_else(|| Error::Refused(format!("{key} has no session")))?;
        match hearer {
            Hearer::Build(build) => self.tell_session(conn, &build, text),
            Hearer::Plan(plan) => {
                let text = prw_sessions::story::StoryLine::of(self.state_dir).added(&plan, text);
                self.build_from(&plan, &text)
                    .map(|id| Heard::Typed(id.to_string()))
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
        let live = Ticket::of(conn, &session.key.to_string())
            .sessions(conn)?
            .iter()
            .any(|one| one.id == session.id);
        let ran = if live {
            let host = session
                .host
                .as_ref()
                .ok_or_else(|| Error::Stored(format!("{} has no valid host", session.id)))?;
            if let Sent::NotNow(wait) =
                Sender::new(self.state_dir, self.sessions).to_host(host, text)?
            {
                return Ok(Heard::Waits(session.id.to_string(), wait));
            }
            session.id.to_string()
        } else {
            let git = self.git.ok_or(&GitError::NoGit);
            session
                .go_on(self.state_dir, self.sessions, self.programs, git, text)?
                .to_string()
        };
        Ok(Heard::Typed(ran))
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
