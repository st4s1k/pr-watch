use prw_store::store::Db;
use serde_json::Value;

use crate::decision::Action;
use crate::reopen::Reopen;
use crate::round::Round;
use crate::rules::owedword::OwedOutcome;
use crate::shell::Act;
use crate::tellowed::TellOwed;
use crate::ticketrun::TicketRun;

pub struct FlowAct<'a> {
    pub run: &'a TicketRun<'a>,
    pub key: &'a str,
    pub row: &'a Value,
    pub now: i64,
}

impl Act for FlowAct<'_> {
    fn act(&self, conn: &mut Db, action: &Action) -> Vec<String> {
        let key = self.key;
        match action {
            Action::TellOwed(word) => TellOwed { run: self.run }
                .one(conn, key, *word)
                .map(OwedOutcome::line)
                .into_iter()
                .collect(),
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
            Action::MirrorRound => {
                Round::mirror(conn, key, self.now);
                Vec::new()
            }
            Action::Say(_)
            | Action::Log(_)
            | Action::WaitForSibling(_)
            | Action::StartSession { .. }
            | Action::Recovered(_)
            | Action::Report { .. } => Vec::new(),
        }
    }
}
