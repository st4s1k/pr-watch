use std::path::Path;

use prw_core::log::{self, OrLog};
use prw_sessions::record::Record;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::decision::{Action, Start};
use crate::failedstart::FailedStart;
use crate::shell::Act;
use crate::step::Step;
use crate::ticket::Ticket;
use crate::ticketrun::TicketRun;
use crate::Error;

pub struct EndedAct<'a> {
    pub state_dir: &'a StateDir,
    pub run: &'a TicketRun<'a>,
    pub reg: &'a Registry,
    pub session: Option<&'a Record>,
    pub now: i64,
}

impl EndedAct<'_> {
    fn again(&self, conn: &mut Db, key: &str, session: &Record) -> String {
        let has = session.has_conversation(Path::new(&session.folder));
        let went = if has {
            Record::set_restarted(conn, &session.id, true)
                .map_err(Error::from)
                .and_then(|()| match self.run.pick_up(conn, key, session) {
                    Ok(active) => {
                        if active != session.id {
                            Record::set_restarted(conn, &active, true)?;
                        }
                        Ok(())
                    }
                    Err(why) => {
                        Record::set_restarted(conn, &session.id, false)
                            .or_log("give back restart retry");
                        Err(why)
                    }
                })
        } else {
            self.run.pick_up(conn, key, session).and_then(|active| {
                Record::set_restarted(conn, &session.id, true)?;
                if active != session.id {
                    Record::set_restarted(conn, &active, true)?;
                }
                Ok(())
            })
        };
        let said = match went {
            Ok(()) => {
                FailedStart { unit: key }.clear(conn);
                format!(
                    "{key}: its session ended; started again at {}",
                    clock::stamp(self.now)
                )
            }
            Err(why) => {
                if let Some(held) = why.gate_hold() {
                    let ticket = Ticket::of(conn, key);
                    let resume_to = ticket.step().unwrap_or(Step::Plan);
                    ticket
                        .hold_for_gate(conn, self.reg, resume_to, held, self.now)
                        .or_log("hold ticket for gate");
                    format!(
                        "{key}: {}",
                        prw_sessions::Held::row_words(held.until, self.now)
                    )
                } else {
                    FailedStart { unit: key }.keep(conn, self.now);
                    format!("{key}: its session ended; starting it again failed: {why}")
                }
            }
        };
        log::action(&said);
        said
    }
}

impl Act for EndedAct<'_> {
    fn act(&self, conn: &mut Db, action: &Action) -> Vec<String> {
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
            | Action::TellOwed(_)
            | Action::RestartFix
            | Action::BeginPlan
            | Action::MirrorRound
            | Action::WaitForSibling(_)
            | Action::StartSession { .. } => Vec::new(),
        }
    }
}
