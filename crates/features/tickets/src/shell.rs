use prw_core::log;
use prw_store::registry::Registry;
use prw_store::shell::{Shell as StoreShell, ShellError};
use prw_store::store::Db;

use crate::decision::{Action, Decision};
use crate::Error;

pub trait Act {
    fn act(&self, conn: &mut Db, action: &Action) -> Vec<String>;
}

pub struct Shell<'a> {
    pub reg: &'a Registry,
    pub now: i64,
}

impl Shell<'_> {
    pub fn run(
        &self,
        conn: &mut Db,
        decision: &Decision,
        act: &dyn Act,
    ) -> Result<Vec<String>, Error> {
        let moved = StoreShell {
            reg: self.reg,
            now: self.now,
        }
        .commit(conn, &decision.changes)
        .map_err(|err| match err {
            ShellError::Stale => Error::Stale,
            ShellError::Broken(why) => Error::from(why),
        })?;
        if !moved {
            return Ok(Vec::new());
        }
        let mut lines = Vec::new();
        for action in &decision.actions {
            match action {
                Action::Say(line) => lines.push(line.clone()),
                Action::Log(line) => {
                    log::action(line);
                    lines.push(line.clone());
                }
                Action::TellToFinish
                | Action::RestartFix
                | Action::BeginPlan
                | Action::MirrorRound
                | Action::WaitForSibling(_)
                | Action::StartSession { .. }
                | Action::Recovered(_)
                | Action::Report { .. } => lines.extend(act.act(conn, action)),
            }
        }
        Ok(lines)
    }
}

#[cfg(test)]
#[path = "tests/shell.rs"]
mod tests;
