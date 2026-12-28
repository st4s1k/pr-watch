use prw_core::log::{self, OrLog};
use prw_core::parkedexit::ParkedExit;
use prw_pr::engine::TicketQuestions;
use prw_sessions::end::End;
use prw_sessions::lane::Lane;
use prw_sessions::launch::Started;
use prw_sessions::record::Record;
use prw_store::door;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::auto::Auto;
use crate::endedact::EndedAct;
use crate::endedsession::EndedSession;
use crate::failedstart::FailedStart;
use crate::question::Question;
use crate::read::Read;
use crate::rules::ended::{
    EndedBlock, EndedEligibility, Ending, OverCheck, ReadPresence, ResumeGuard, ResumeOutcome,
    SessionState, NOTE,
};
use crate::shell::Shell;
use crate::testing::Testing;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::unread::Unread;
use crate::Error;
use crate::{prs::TicketPrs, read};

pub struct Ended<'a> {
    pub state_dir: &'a StateDir,
}

impl Ended<'_> {
    fn over(&self, conn: &Db, prs: &TicketPrs, key: &str) -> bool {
        let data = Read::kept(conn);
        let row = read::all(&data).into_iter().find(|row| row["key"] == key);
        let read = match row.as_ref() {
            None => ReadPresence::Missing,
            Some(row) if row["mine"] == true => ReadPresence::Mine,
            Some(_) => ReadPresence::NotMine,
        };
        OverCheck {
            read,
            done_in_jira: row.is_some_and(read::done),
            delivered_status: row.is_some_and(|row| {
                Testing::given(self.state_dir).delivered(row["status"].as_str().unwrap_or(""))
            }),
            pr_delivered: prs.delivered_in_round(conn, key),
        }
        .over()
    }

    pub fn of(&self, conn: &Db, prs: &TicketPrs, key: &str) -> Option<EndedSession> {
        let ticket = Ticket::of(conn, key);
        let step = ticket.step();
        if !EndedEligibility::step_can_end(step) {
            return None;
        }
        let block = if ticket.is_parked() {
            EndedBlock::Parked
        } else if !ticket.has_no_session(conn) {
            EndedBlock::MayBeLive
        } else if Question::asked(conn, key).is_some() || Question::open_for_others(conn, key) {
            EndedBlock::QuestionOpen
        } else {
            EndedBlock::None
        };
        if block != EndedBlock::None {
            return None;
        }
        let last = ticket.last_found(conn).unwrap_or_default();
        let done = match (last.lost.first(), &last.read) {
            (Some(lost), _) => Some(lost.done_since(conn)),
            (None, Some(one)) if one.state == "ended" => Some(one.done_since(conn)),
            (None, _) => None,
        };
        let session = done.map_or(SessionState::AbsentOrLive, |done| SessionState::Ended {
            done_since: done.unwrap_or(true),
        });
        let mut eligibility = EndedEligibility {
            step,
            block,
            session,
            over: false,
        };
        if !eligibility.can_check_over() {
            return None;
        }
        eligibility.over = self.over(conn, prs, key);
        eligibility.eligible().then(|| EndedSession::of(last.read))
    }

    pub fn parked_resumable(&self, conn: &Db, prs: &TicketPrs, key: &str) -> Option<EndedSession> {
        let ticket = Ticket::of(conn, key);
        if !ticket.is_parked()
            || ParkedExit::of(&crate::step::table(), ticket.id()) != ParkedExit::Stop
            || !ticket.has_no_session(conn)
            || Question::asked(conn, key).is_some()
            || Question::open_for_others(conn, key)
            || self.over(conn, prs, key)
        {
            return None;
        }
        let last = ticket.last_found(conn).unwrap_or_default();
        Some(EndedSession::of(
            last.read.filter(|one| one.state == "ended"),
        ))
    }

    pub fn manual_of(&self, conn: &Db, prs: &TicketPrs, key: &str) -> Option<EndedSession> {
        self.of(conn, prs, key)
            .or_else(|| self.parked_resumable(conn, prs, key))
    }

    pub fn line(&self, conn: &Db, prs: &TicketPrs, key: &str) -> Option<Value> {
        EndedEligibility::line(EndedSession::end_of(self.of(conn, prs, key).as_ref()))
    }

    pub fn resume_in(
        &self,
        lane: &impl Lane,
        run: &TicketRun<'_>,
        key: &str,
    ) -> Result<String, Error> {
        let (session, was_parked) = lane.read(|conn| {
            let prs = TicketPrs::read(conn);
            let ended = self.of(conn, &prs, key);
            let (found, parked) = match ended {
                Some(session) => (Some(session), false),
                None => match self.parked_resumable(conn, &prs, key) {
                    Some(session) => (Some(session), true),
                    None => (None, false),
                },
            };
            let on_it = if found.is_some() {
                Ticket::of(conn, key).on_it(self.state_dir, conn, run.branches)?
            } else {
                None
            };
            let outcome = ResumeGuard {
                eligible: found.is_some(),
                on_it: on_it.as_deref(),
            }
            .decide();
            match (outcome, found) {
                (ResumeOutcome::Ready, Some(session)) => Ok::<_, Error>((session, parked)),
                (ResumeOutcome::OnIt(line), _) => Err(Error::Refused(line)),
                _ => Err(Error::Refused(format!(
                    "{key} has no ended session to resume"
                ))),
            }
        })??;
        let (reply, clear_restarted) = match session {
            EndedSession::Unread => {
                let started = run.fresh_plan_started_in(lane, key)?;
                let id = match &started {
                    Started::Started(id) | Started::Has(id) => id.clone(),
                };
                (crate::work::started(started, key), vec![id])
            }
            EndedSession::GoesOn(session) => {
                let id = run.pick_up_in(lane, key, &session)?;
                let mut ids = vec![session.id];
                if id != ids[0] {
                    ids.push(id.clone());
                }
                (format!("{key}: resumed, session {id} goes on"), ids)
            }
        };
        if was_parked || !clear_restarted.is_empty() {
            let own = key.to_string();
            lane.write(move |conn| {
                if was_parked {
                    door::Kept::unpark(conn, crate::flow::TABLE, &own, "resumed by you")?;
                }
                for id in &clear_restarted {
                    Record::set_restarted(conn, id, false)?;
                }
                Ok::<_, Error>(())
            })??;
        }
        Ok(reply)
    }

    #[cfg(test)]
    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        self.follow_on(
            reg,
            conn,
            run,
            data,
            now,
            &prw_pr::pictureshelf::PictureShelf::new(),
        )
    }

    pub fn follow_on(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Vec<String> {
        let state_dir = self.state_dir;
        End::of(state_dir, run.sessions, run.programs)
            .reap(conn)
            .or_log("reap ended sessions");
        let Some(prs) = Unread::or_waits(
            TicketPrs::read_checked_on(conn, shelf).map_err(Unread::PullRequests),
            "resuming ended sessions",
        ) else {
            return Vec::new();
        };
        let auto = Auto { state_dir };
        let again = auto.switch("auto_plan") && auto.working(now);
        let shell = Shell { reg, now };
        let mut lines = Vec::new();
        for key in read::all(data).iter().filter_map(|row| row["key"].as_str()) {
            if let Err(why) = TicketQuestions::all(conn, key) {
                log::action(&format!("tickets: {why}; its ended session waits"));
                continue;
            }
            let session = self.of(conn, &prs, key);
            let failed_at = FailedStart { unit: key }.at(conn);
            let ending = Ending {
                key,
                last: EndedSession::end_of(session.as_ref()),
                noted: keep::Keep::on(conn)
                    .note_get(NOTE, key)
                    .ok()
                    .flatten()
                    .is_some(),
                again,
                parked: Ticket::of(conn, key).is_parked(),
                failed_at,
                now,
            };
            let act = EndedAct {
                state_dir,
                run,
                reg,
                session: session.as_ref().and_then(EndedSession::record),
                now,
            };
            lines.extend(shell.run(conn, &ending.decide(), &act).unwrap_or_default());
        }
        lines
    }
}

#[cfg(test)]
#[path = "tests/ended.rs"]
mod tests;
