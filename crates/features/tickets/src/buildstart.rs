use std::sync::Arc;

use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::state::State;
use prw_core::table::Who;
use prw_sessions::end::End;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::launch::Launcher;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::StateVersion;

use crate::event::StepEvent;
use crate::rules::storystart::StoryPlan;
use crate::rules::ticketrun::{BuildChoice, BuildPlan};
use crate::steps::Steps;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::Error;

pub(crate) struct BuildStart<'a> {
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Arc<Registry>,
    pub key: &'a str,
    pub who: Who<'static>,
    pub version: Option<StateVersion>,
    pub why: &'a str,
    pub now: i64,
}

impl BuildStart<'_> {
    pub(crate) fn start(&self, conn: &mut Db) -> Result<String, Error> {
        self.start_in(&Direct::on(conn))
    }

    pub(crate) fn start_in(&self, lane: &impl Lane) -> Result<String, Error> {
        let pinned = lane.read(|conn| {
            let ticket = Ticket::of(conn, self.key);
            if self.who == Who::You && !ticket.takes(self.reg, StepEvent::BuildIt, Who::You) {
                let word = ticket.step().map(|step| step.def().word);
                return Err(Error::Refused(StoryPlan::build_it_refusal(self.key, word)));
            }
            Steps::builds(self.run.state_dir, conn, self.key)?;
            let pinned = ticket.pinned(self.version)?;
            ticket.sessions(conn)?;
            Ok(pinned)
        })??;
        let (own, shared, who, why, now) = (
            self.key.to_string(),
            Arc::clone(self.reg),
            self.who,
            self.why.to_string(),
            self.now,
        );
        lane.write(move |conn| {
            if who == Who::You {
                Ticket::of(conn, &own).move_as(conn, &shared, StepEvent::BuildIt, who, pinned, now)
            } else {
                Ticket::of(conn, &own)
                    .advance(conn, &shared, StepEvent::BuildIt, &why, who, now)
                    .map(drop)
            }
        })??;
        match self.session_in(lane) {
            Ok(said) => {
                let (own, who, now) = (self.key.to_string(), self.who, self.now);
                lane.write(move |conn| {
                    crate::mirror::Mirror { key: &own, now }.built(conn, who);
                })
                .or_log("mirror built");
                Ok(said)
            }
            Err(why) => {
                if self.who != Who::You {
                    if let Some(held) = why.gate_hold().cloned() {
                        let (own, shared, now) =
                            (self.key.to_string(), Arc::clone(self.reg), self.now);
                        let said = prw_sessions::Held::row_words(held.until, now);
                        lane.write(move |conn| {
                            Ticket::of(conn, &own)
                                .hold_for_gate(conn, &shared, crate::step::Step::Build, &held, now)
                                .or_log("hold ticket for gate");
                        })
                        .or_log("hold ticket for gate");
                        return Ok(format!("{}: {said}", self.key));
                    }
                }
                self.move_back_not_built(lane);
                Err(why)
            }
        }
    }

    fn move_back_not_built(&self, lane: &impl Lane) {
        let (own, shared, now) = (self.key.to_string(), Arc::clone(self.reg), self.now);
        if let Err(err) = lane.write(move |conn| {
            let ticket = Ticket::of(conn, &own);
            match ticket.sessions(conn) {
                Ok(live) if live.iter().any(|one| one.kind == Kind::Build) => return,
                Ok(_) => {}
                Err(why) => {
                    log::action(&format!(
                        "tickets: {own}: not moved back after failed build start: {why}"
                    ));
                    return;
                }
            }
            if let Err(back) = ticket.advance(
                conn,
                &shared,
                StepEvent::NotBuilt,
                "build session could not start",
                Who::App,
                now,
            ) {
                log::action(&format!(
                    "tickets: {own}: move back after failed build start refused: {back}"
                ));
            }
        }) {
            log::action(&format!(
                "tickets: {}: move back after failed build start failed: {err}",
                self.key
            ));
        }
    }

    fn session_in(&self, lane: &impl Lane) -> Result<String, Error> {
        let state_dir = self.run.state_dir;
        let key = self.key;
        let session = lane
            .read(|conn| Ticket::of(conn, key).last_found(conn))??
            .read;
        let choice = BuildPlan::choice(
            key,
            session.as_ref().map(|one| one.id.as_str()),
            session.as_ref().map(|one| one.kind),
        );
        let (choice, session) = match (choice, session) {
            (BuildChoice::NoSession(line), _) => return Ok(line),
            (choice, Some(session)) => (choice, session),
            (BuildChoice::ResumeBuild(line) | BuildChoice::FromPlan(line), None) => {
                return Ok(line);
            }
        };
        let input = self.run.build_input_in(lane, key, &session)?;
        let input = input.as_str();
        let end = End::of(state_dir, self.run.sessions, self.run.programs);
        for live in lane.read(|conn| Ticket::of(conn, key).sessions(conn))?? {
            end.close_in(lane, &live)?;
        }
        match choice {
            BuildChoice::ResumeBuild(_) => {
                let id = Launcher::resume_only(
                    state_dir,
                    self.run.sessions,
                    self.run.programs,
                    &session.id,
                    input,
                )?;
                Ok(format!("{key}: building, session {id} goes on"))
            }
            BuildChoice::FromPlan(from_id) => {
                let id = self
                    .run
                    .build_from_as(&session, input, self.who == Who::You)?;
                Ok(format!(
                    "{key}: building, session {id} goes on from {from_id}"
                ))
            }
            BuildChoice::NoSession(line) => Ok(line),
        }
    }
}
