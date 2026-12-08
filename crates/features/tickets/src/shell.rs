use prw_core::log;
use prw_core::table::Registry;
use prw_store::door::{Moved, Sent};
use prw_store::keep;
use prw_store::store::{Connection, Store};
use prw_types::failure::Failure;
use rusqlite::Transaction;

use crate::decision::{Action, Change, Decision};
use crate::Error;

enum Undo {
    Stale(Sent),
    Broken(Failure),
}

impl From<Failure> for Undo {
    fn from(why: Failure) -> Self {
        Undo::Broken(why)
    }
}

impl From<rusqlite::Error> for Undo {
    fn from(why: rusqlite::Error) -> Self {
        Undo::Broken(Failure::from(why))
    }
}

pub trait Act {
    fn act(&self, conn: &mut Connection, action: &Action) -> Vec<String>;
}

pub struct Shell<'a> {
    pub reg: &'a Registry,
    pub now: i64,
}

impl Shell<'_> {
    pub fn run(
        &self,
        conn: &mut Connection,
        decision: &Decision,
        act: &dyn Act,
    ) -> Result<Vec<String>, Error> {
        let sent = match Store::write(conn, |tx| self.apply(tx, &decision.changes)) {
            Ok(sent) => sent,
            Err(Undo::Stale(sent)) => {
                let _ = sent.told();
                return Err(Error::Stale);
            }
            Err(Undo::Broken(why)) => return Err(Error::from(why)),
        };
        let mut moved = true;
        for one in sent {
            match one.told()? {
                Moved::Moved { .. } => {}
                Moved::Same { .. } => moved = false,
            }
        }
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
                | Action::WaitForSibling(_)
                | Action::StartSession { .. }
                | Action::Recovered(_)
                | Action::Report { .. } => lines.extend(act.act(conn, action)),
            }
        }
        Ok(lines)
    }

    fn apply(&self, tx: &Transaction, changes: &[Change]) -> Result<Vec<Sent>, Undo> {
        let mut sent = Vec::new();
        for change in changes {
            match change {
                Change::Note { kind, key, value } => {
                    keep::put_note(tx, kind, key, &value.to_string())?;
                }
                Change::Clear { kind, key } => keep::clear_note(tx, kind, key)?,
                Change::Move(one) => {
                    let by = one.by.to_string();
                    let done = one
                        .call(&by)
                        .apply(tx, self.reg, self.now, Some(one.read))?;
                    match done.answer() {
                        Err(why) if why.is_stale() => return Err(Undo::Stale(done)),
                        Err(_) => {
                            sent.push(done);
                            break;
                        }
                        Ok(_) => sent.push(done),
                    }
                }
            }
        }
        Ok(sent)
    }
}

#[cfg(test)]
#[path = "tests/shell.rs"]
mod tests;
