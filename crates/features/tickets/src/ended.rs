use prw_core::log::OrLog;
use prw_sessions::end::End;
use prw_sessions::lane::Lane;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::auto::Auto;
use crate::endedact::EndedAct;
use crate::question::Question;
use crate::read::Read;
use crate::rules::auto::FAILED_START_NOTE;
use crate::rules::ended::{Ending, NOTE};
use crate::shell::Shell;
use crate::step::Step;
use crate::testing::Testing;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::Error;
use crate::{prs::TicketPrs, read};

const SESSION_STEPS: [Step; 4] = [Step::Read, Step::Plan, Step::Build, Step::Test];

pub struct Ended<'a> {
    pub state_dir: &'a StateDir,
}

impl Ended<'_> {
    fn over(&self, conn: &Db, prs: &TicketPrs, key: &str) -> bool {
        let data = Read::kept(conn);
        let Some(row) = read::all(&data).into_iter().find(|row| row["key"] == key) else {
            return true;
        };
        row["mine"] != true
            || read::done(row)
            || Testing::given(self.state_dir).delivered(row["status"].as_str().unwrap_or(""))
            || prs.delivered(key)
    }

    pub fn of(&self, conn: &Db, prs: &TicketPrs, key: &str) -> Option<Record> {
        let ticket = Ticket::of(conn, key);
        ticket.step().filter(|step| SESSION_STEPS.contains(step))?;
        if !ticket.sessions(conn).is_empty()
            || Question::asked(conn, key).is_some()
            || Question::open_for_others(conn, key)
        {
            return None;
        }
        ticket
            .last_session(conn)
            .filter(|one| one.state == "ended" && !one.done_since(conn).unwrap_or(true))
            .filter(|_| !self.over(conn, prs, key))
    }

    pub fn line(&self, conn: &Db, prs: &TicketPrs, key: &str) -> Option<Value> {
        self.of(conn, prs, key).map(|_| {
            json!({"kind": "ended", "tone": "you", "text": "Its session ended",
            "title": "Its session ended with no Stop of yours. Resume goes on from its plan"})
        })
    }

    pub fn resume_in(
        &self,
        lane: &impl Lane,
        run: &TicketRun<'_>,
        key: &str,
    ) -> Result<String, Error> {
        let session = lane.read(|conn| {
            let session = self
                .of(conn, &TicketPrs::read(conn), key)
                .ok_or_else(|| Error::Refused(format!("{key} has no ended session to resume")))?;
            if let Some(line) = Ticket::of(conn, key).on_it(self.state_dir, conn, run.branches)? {
                return Err(Error::Refused(line));
            }
            Ok::<_, Error>(session)
        })??;
        let id = session.id.clone();
        lane.write(move |conn| Record::set_restarted(conn, &id, false))?
            .map_err(Error::from)?;
        let id = run.pick_up_in(lane, key, &session)?;
        Ok(format!("{key}: resumed, session {id} goes on"))
    }

    pub fn follow(
        &self,
        reg: &Registry,
        conn: &mut Db,
        run: &TicketRun<'_>,
        data: &Value,
        now: i64,
    ) -> Vec<String> {
        let state_dir = self.state_dir;
        End::of(state_dir, run.sessions, run.programs)
            .reap(conn)
            .or_log("reap ended sessions");
        let auto = Auto { state_dir };
        let again = auto.switch("auto_plan") && auto.working(now);
        let shell = Shell { reg, now };
        let prs = TicketPrs::read(conn);
        let mut lines = Vec::new();
        for key in read::all(data).iter().filter_map(|row| row["key"].as_str()) {
            let session = self.of(conn, &prs, key);
            let failed_at = keep::Keep::on(conn)
                .note_get(FAILED_START_NOTE, key)
                .ok()
                .flatten()
                .and_then(|value| value.parse::<i64>().ok());
            let ending = Ending {
                key,
                restarted: session.as_ref().map(|one| one.restarted),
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
                session: session.as_ref(),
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
