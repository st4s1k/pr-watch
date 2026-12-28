use std::sync::Arc;

use prw_core::log::OrLog;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::GitError;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_sessions::lane::Lane;
use prw_sessions::record::Record;
use prw_store::{keep, registry::Registry, store::Db};
use prw_types::prkey::PrKey;

use crate::claims::Claims;
use crate::event::StepEvent;
use crate::prs::TicketPrs;
use crate::rules::ticketrun::{ReworkPlan, ReworkResume};
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::Error;

pub(crate) struct Rework<'a> {
    pub(crate) run: &'a TicketRun<'a>,
}

impl Rework<'_> {
    fn session(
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

    fn read(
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
        let session = Self::session(conn, key, ticket.as_ref())?;
        let (was_stopped, claim_held, found_hold) = match ticket.as_ref() {
            Some(t) if Ticket::of(conn, t.as_str()).step() == Some(Step::Stopped) => {
                let claim_held = Claims::held(conn, t.as_str());
                let found_hold = if claim_held.is_none() {
                    Ticket::of(conn, t.as_str()).found(
                        self.run.state_dir,
                        conn,
                        &TicketPrs::read(conn),
                        self.run.branches,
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

    pub(crate) fn resume_in(
        &self,
        lane: &impl Lane,
        reg: &Arc<Registry>,
        key: &str,
        now: i64,
    ) -> Result<String, Error> {
        let (ticket, session, was_stopped) = lane.read(|conn| self.read(conn, key))??;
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
                self.run.state_dir,
                self.run.sessions,
                self.run.programs,
                self.run.git.ok_or(&GitError::NoGit),
                session.go_on_words(),
            ) {
                Ok(id) => Ok(format!("{key}: session {id} goes on")),
                Err(prw_sessions::Error::RunsAlready(_)) => Ok(line),
                Err(why) => Err(Error::from(why)),
            },
            (ReworkResume::AlreadyRunning(line), _, _) => Ok(line),
            (ReworkResume::FreshPlan, _, Some(ticket)) => {
                self.run.fresh_plan_in(lane, ticket.as_str())
            }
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
}
