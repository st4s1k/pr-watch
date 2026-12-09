use crate::Error;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::session::Tool;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::launch::Launcher;
use prw_sessions::{
    end::End,
    options::{Job, Pass},
    record::Record,
};
use prw_store::store::Connection;
use prw_types::statedir::StateDir;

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
        jira: Option<&dyn TicketBoard>,
        id: &prw_types::SessionId,
        text: &str,
    ) -> Result<(), Error> {
        match self {
            Restart::Now => {
                let mut conn = prw_store::store::open(&state_dir.db())?;
                let session = Record::get(&conn, id)?
                    .ok_or_else(|| Error::Refused(format!("no session {id} is kept")))?;
                End::of(state_dir, sessions, programs, jira).close(&mut conn, &session)?;
                Launcher::resume_only(state_dir, sessions, programs, jira, id, text)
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
        conn: &mut Connection,
        key: &str,
        name: &str,
        how: &Restart,
    ) -> Result<String, Error> {
        let state_dir = self.state_dir;
        Words { session: "", key }.move_check(state_dir, conn, name)?;
        let session = Ticket::of(conn, key)
            .last_session(conn)
            .ok_or_else(|| Error::NoSessionWorks(key.to_string()))?;
        let folder =
            Work::checkout(state_dir, self.git, self.branches, name, key)?.unwrap_or_default();
        let id = Self::renamed(conn, &session, name)?;
        Work {
            repo: name.into(),
            folder: folder.clone(),
            branch: Work::of(conn, key)
                .map(|old| old.branch)
                .unwrap_or_default(),
        }
        .keep(conn, key)?;
        Record::retarget(conn, &id, session.kind, &folder)?;
        let line = Words::moved_line(name);
        how.run(
            state_dir,
            self.sessions,
            self.programs,
            self.jira,
            &id,
            &format!("{line} Your folder is now {folder}: go on there."),
        )?;
        Ok(line)
    }

    fn renamed(
        conn: &mut Connection,
        session: &Record,
        repo: &str,
    ) -> Result<prw_types::SessionId, Error> {
        let pr = session
            .pr
            .parse::<prw_types::prkey::PrKey>()
            .map_or(String::new(), |pr| pr.number().to_string());
        let key = session.key.to_string();
        let id: prw_types::SessionId = Job {
            kind: session.kind,
            repo,
            pr: &pr,
            ticket: &key,
            folder: None,
            input: "",
            short: false,
            pass: Pass::Full,
            model: None,
        }
        .name()
        .parse()
        .map_err(|why| Error::Refused(format!("{why}")))?;
        Record::rename(conn, &session.id, &id)?;
        Ok(id)
    }
}

#[cfg(test)]
#[path = "tests/repomove.rs"]
mod tests;
