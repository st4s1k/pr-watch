use crate::Error;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::programs::Programs;
use prw_core::session::Tool;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::lane::{Direct, Lane};
use prw_sessions::launch::Launcher;
use prw_sessions::{end::End, record::Record};
use prw_store::store::Db;
use prw_types::statedir::StateDir;

use crate::beforemove::BeforeMove;
use crate::leftcheckout::LeftCheckout;
use crate::livepart::LivePart;
use crate::ticket::Ticket;
use crate::words::Words;
use crate::work::Work;

pub enum Restart {
    Now,
    Detached,
}

impl Restart {
    fn run(
        &self,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
        id: &prw_types::SessionId,
        text: &str,
    ) -> Result<(), Error> {
        match self {
            Restart::Now => {
                let mut conn = prw_store::store::open(&state_dir.db())?;
                let session = Record::get(&conn, id)?
                    .ok_or_else(|| Error::Refused(format!("no session {id} is kept")))?;
                End::of(state_dir, sessions, programs).close(&mut conn, &session)?;
                Launcher::resume_only(state_dir, sessions, programs, id, text)
                    .map(|_| ())
                    .map_err(Error::from)
            }
            Restart::Detached => programs
                .prw(
                    Tool::TicketWorkflow,
                    &[
                        "sessions".into(),
                        "restart".into(),
                        id.to_string(),
                        text.into(),
                    ],
                )
                .map(|_| ())
                .map_err(|why| Error::Refused(format!("the move cannot start: {why}"))),
        }
    }
}

pub struct RepoMove<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub jira: Option<&'a dyn TicketBoard>,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
}

impl RepoMove<'_> {
    pub fn run(
        &self,
        conn: &mut Db,
        key: &str,
        name: &str,
        how: &Restart,
    ) -> Result<String, Error> {
        self.run_in(&Direct::on(conn), key, name, how)
    }

    pub fn run_in(
        &self,
        lane: &impl Lane,
        key: &str,
        name: &str,
        how: &Restart,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        let (session, work, takes_up) = lane.read(|conn| {
            let work = Words { session: "", key }.move_check(state_dir, conn, name)?;
            let session = Ticket::of(conn, key)
                .last_session(conn)?
                .ok_or_else(|| Error::NoSessionWorks(key.to_string()))?;
            let takes_up = LeftCheckout::noted(conn, key, name)?;
            Ok::<_, Error>((session, work, takes_up))
        })??;
        let folder =
            Work::checkout(state_dir, self.git, self.branches, name, key)?.unwrap_or_default();
        let before = BeforeMove {
            key: key.to_string(),
            session,
            leaves: LeftCheckout::behind(state_dir, key, &work),
            takes_up,
            work,
        };
        let (repo, kept, moving) = (name.to_string(), folder.clone(), before.clone());
        let id = lane.write(move |conn| moving.move_to(conn, &repo, &kept))??;
        let line = Words::moved_line(name);
        let end = End::of(state_dir, self.sessions, self.programs);
        let started = LivePart::end_for_its_ticket(lane, &end, key, name).and_then(|()| {
            how.run(
                state_dir,
                self.sessions,
                self.programs,
                &id,
                &format!("{line} Your ticket is {key}. Your folder is now {folder}: go on there."),
            )
        });
        if let Err(first) = started {
            lane.write(move |conn| before.put_back(conn, &id))
                .map_err(Error::from)
                .and_then(|put| put)
                .or_log("put a ticket back after a move that did not start");
            return Err(first);
        }
        Ok(line)
    }
}

#[cfg(test)]
#[path = "tests/repomove.rs"]
mod tests;
