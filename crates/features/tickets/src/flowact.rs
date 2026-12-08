use prw_store::store::Connection;
use serde_json::Value;

use crate::decision::Action;
use crate::reopen::Reopen;
use crate::shell::Act;
use crate::ticketrun::TicketRun;

pub struct FlowAct<'a> {
    pub run: &'a TicketRun<'a>,
    pub key: &'a str,
    pub row: &'a Value,
}

impl Act for FlowAct<'_> {
    fn act(&self, conn: &mut Connection, action: &Action) -> Vec<String> {
        let key = self.key;
        match action {
            Action::TellToFinish => self.run.tell_to_finish(conn, key).into_iter().collect(),
            Action::RestartFix => Reopen {
                state_dir: self.run.state_dir,
                key,
            }
            .restart(conn)
            .err()
            .map(|why| format!("{key}: its fix branch was not kept: {why}"))
            .into_iter()
            .collect(),
            Action::BeginPlan => vec![self
                .run
                .begin_plan(conn, key, self.row)
                .unwrap_or_else(|why| format!("{key}: its plan did not start: {why}"))],
            Action::Say(_)
            | Action::Log(_)
            | Action::WaitForSibling(_)
            | Action::StartSession { .. }
            | Action::Recovered(_)
            | Action::Report { .. } => Vec::new(),
        }
    }
}
