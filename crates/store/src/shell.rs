use prw_core::log::OrLog;
use prw_types::failure::{stale, Failure};

use crate::decision::{Change, Decision, Move};
use crate::door::{Moved, Sent};
use crate::keep;
use crate::registry::Registry;
use crate::store::{Db, SqlError, Tx};

#[derive(Debug, PartialEq)]
pub enum ShellError {
    Stale,
    Broken(Failure),
}

impl ShellError {
    pub fn into_failure(self) -> Failure {
        match self {
            ShellError::Stale => stale("it changed meanwhile: read it again"),
            ShellError::Broken(why) => why,
        }
    }
}

impl From<Failure> for ShellError {
    fn from(why: Failure) -> Self {
        ShellError::Broken(why)
    }
}

enum Undo {
    Stale(Sent),
    Broken(Failure),
}

impl From<Failure> for Undo {
    fn from(why: Failure) -> Self {
        Undo::Broken(why)
    }
}

impl From<SqlError> for Undo {
    fn from(why: SqlError) -> Self {
        Undo::Broken(Failure::from(why))
    }
}

enum MoveStep {
    Next(Sent),
    Stop(Sent),
}

pub trait Act<A> {
    fn act(&self, conn: &mut Db, action: &A) -> Vec<String>;
}

pub struct Shell<'a> {
    pub reg: &'a Registry,
    pub now: i64,
}

impl Shell<'_> {
    pub fn apply_changes(
        &self,
        conn: &mut Db,
        changes: &[Change],
    ) -> Result<Vec<Moved>, ShellError> {
        let sent = match single_pr_key(changes) {
            Some(pr_key) => conn.write_tracked(Some(pr_key), |tx| self.apply(tx, changes)),
            None => conn.write(|tx| self.apply(tx, changes)),
        };
        let sent = match sent {
            Ok(sent) => sent,
            Err(Undo::Stale(sent)) => {
                sent.told().or_log("stale move");
                return Err(ShellError::Stale);
            }
            Err(Undo::Broken(why)) => return Err(ShellError::Broken(why)),
        };
        let mut moved = Vec::with_capacity(sent.len());
        for one in sent {
            moved.push(one.told()?);
        }
        Ok(moved)
    }

    pub fn commit(&self, conn: &mut Db, changes: &[Change]) -> Result<bool, ShellError> {
        let moved = self.apply_changes(conn, changes)?;
        Ok(moved.iter().all(|one| matches!(one, Moved::Moved { .. })))
    }

    pub fn run<A>(
        &self,
        conn: &mut Db,
        decision: &Decision<A>,
        act: &dyn Act<A>,
    ) -> Result<Vec<String>, ShellError> {
        if !self.commit(conn, &decision.changes)? {
            return Ok(Vec::new());
        }
        let mut lines = Vec::new();
        for action in &decision.actions {
            lines.extend(act.act(conn, action));
        }
        Ok(lines)
    }

    fn apply(&self, tx: &Tx<'_>, changes: &[Change]) -> Result<Vec<Sent>, Undo> {
        let mut sent = Vec::new();
        for change in changes {
            match change {
                Change::Note { kind, key, value } => {
                    keep::put_note(tx, kind, key, &value.to_string())?;
                }
                Change::NoteText { kind, key, value } => {
                    keep::put_note(tx, kind, key, value)?;
                }
                Change::Clear { kind, key } => keep::clear_note(tx, kind, key)?,
                Change::PutItem { pr, item, kind } => keep::put_item(tx, pr, item, kind)?,
                Change::PutStaged { key, staged } => keep::put_staged(tx, key, staged, self.now)?,
                Change::Move(one) => {
                    let by = one.by.to_string();
                    match self.apply_move(tx, one, &by)? {
                        MoveStep::Next(done) => sent.push(done),
                        MoveStep::Stop(done) => {
                            sent.push(done);
                            break;
                        }
                    }
                }
                Change::MoveSession(one, session) => {
                    let by = format!("session:{session}");
                    match self.apply_move(tx, one, &by)? {
                        MoveStep::Next(done) => sent.push(done),
                        MoveStep::Stop(done) => {
                            sent.push(done);
                            break;
                        }
                    }
                }
            }
        }
        Ok(sent)
    }

    fn apply_move(&self, tx: &Tx<'_>, one: &Move, by: &str) -> Result<MoveStep, Undo> {
        let done = one.call(by).apply(tx, self.reg, self.now, Some(one.read))?;
        match done.answer() {
            Err(why) if why.is_stale() => Err(Undo::Stale(done)),
            Err(_) => Ok(MoveStep::Stop(done)),
            Ok(_) => Ok(MoveStep::Next(done)),
        }
    }
}

fn change_pr_key(change: &Change) -> Option<&str> {
    match change {
        Change::Note { kind, key, .. }
        | Change::NoteText { kind, key, .. }
        | Change::Clear { kind, key } => keep::pr_key_of_note(kind, key),
        Change::PutItem { pr, .. } => Some(pr.as_str()),
        Change::PutStaged { key, .. } => Some(key.as_str()),
        Change::Move(one) | Change::MoveSession(one, _) => {
            if !matches!(one.tbl, "pr" | "pass" | "item") {
                return None;
            }
            let head = one.key.split('/').next()?;
            (head.contains('#') && !head.contains(':')).then_some(head)
        }
    }
}

fn single_pr_key(changes: &[Change]) -> Option<&str> {
    let first = change_pr_key(changes.first()?)?;
    changes
        .iter()
        .skip(1)
        .all(|change| change_pr_key(change) == Some(first))
        .then_some(first)
}

#[cfg(test)]
#[path = "tests/shell.rs"]
mod tests;
