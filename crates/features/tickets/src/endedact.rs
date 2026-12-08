use std::path::Path;

use prw_core::log;
use prw_sessions::record::Record;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::decision::{Action, Start};
use crate::shell::Act;
use crate::ticketrun::TicketRun;
use crate::Error;

pub struct EndedAct<'a> {
    pub state_dir: &'a StateDir,
    pub run: &'a TicketRun<'a>,
    pub session: Option<&'a Record>,
    pub now: i64,
}

impl EndedAct<'_> {
    fn again(&self, conn: &mut Connection, key: &str, session: &Record) -> String {
        let has = session.has_conversation(Path::new(&session.folder));
        let before = if has {
            Record::set_restarted(conn, &session.id, true).map_err(Error::from)
        } else {
            Ok(())
        };
        let went = before.and_then(|()| self.run.pick_up(conn, key, session).map(drop));
        let kept = if has {
            Ok(())
        } else {
            Record::set_restarted(conn, &session.id, true).map_err(Error::from)
        };
        let said = went.and(kept).map_or_else(
            |why| format!("{key}: its session ended; starting it again failed: {why}"),
            |()| {
                format!(
                    "{key}: its session ended; started again at {}",
                    clock::stamp(self.now)
                )
            },
        );
        log::action(&said);
        said
    }
}

impl Act for EndedAct<'_> {
    fn act(&self, conn: &mut Connection, action: &Action) -> Vec<String> {
        match action {
            Action::Recovered(source) => {
                prw_errors::Record::recovered(self.state_dir, source);
                Vec::new()
            }
            Action::Report { .. } => {
                action.report(self.state_dir);
                Vec::new()
            }
            Action::StartSession {
                key,
                start: Start::Again,
            } => self
                .session
                .map(|session| self.again(conn, key, session))
                .into_iter()
                .collect(),
            Action::Say(_)
            | Action::Log(_)
            | Action::TellToFinish
            | Action::RestartFix
            | Action::BeginPlan
            | Action::WaitForSibling(_)
            | Action::StartSession { .. } => Vec::new(),
        }
    }
}
