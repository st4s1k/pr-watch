use prw_core::log;
use prw_store::keep;
use prw_store::pass;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::claim::EndAsk;
use crate::lockbody::{Ended, LockBody, Next, Running, Stop, StopCause};
use crate::lockqa::{Plan, Source};
use crate::note::Note;
use crate::passsteps::{Ending, Pass};
use crate::plan::PlanLimit;
use crate::runs::Runs;
use crate::Error;

pub const STEPS: [&str; 6] = prw_pr::lockline::STEPS;
pub const REFRESH: i64 = 60;
pub(crate) const OFF: &str = "Lock off: this review no longer holds the merge.";
const LOCK: &str = "review-lock";

#[derive(Clone)]
pub enum Off {
    Early(Stop),
    Reviewed {
        no_approval: Option<&'static str>,
        ask: EndAsk,
    },
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Lock {
    pub id: String,
    pub session: String,
    pub head: String,
    pub step: u32,
    pub detail: String,
    pub waiting: String,
    pub skips: Vec<(usize, String)>,
    pub began: i64,
    pub at: i64,
    pub stop: Option<StopCause>,
    pub again: bool,
    pub next: Option<Next>,
}

impl Lock {
    pub fn get(conn: &Db, key: &str) -> Result<Option<Lock>, Failure> {
        Note::read(conn, LOCK, key)
    }

    pub fn all(conn: &Db) -> Result<Vec<(String, Lock)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(LOCK)?
            .into_iter()
            .filter_map(|(key, value)| Some((key, serde_json::from_str(&value).ok()?)))
            .collect())
    }

    pub fn put(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        Note::write(conn, LOCK, key, self)
    }

    pub fn del(conn: &mut Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(LOCK, key)
    }

    pub(crate) fn read_or_keep<T>(key: &str, what: &str, read: Result<T, Failure>) -> Option<T> {
        read.inspect_err(|why| {
            log::action(&format!(
                "{key}: review lock kept this round, its {what} could not be read: {why}"
            ));
        })
        .ok()
    }

    pub fn record_stop(conn: &mut Db, key: &str, stop: Stop) -> Result<(), Failure> {
        if let Some(mut lock) = Self::get(conn, key)? {
            lock.put_stopped(conn, key, stop)?;
        }
        Ok(())
    }

    pub(crate) fn put_stopped(
        &mut self,
        conn: &mut Db,
        key: &str,
        stop: Stop,
    ) -> Result<(), Failure> {
        self.keep_stop(stop);
        self.put(conn, key)
    }

    fn keep_stop(&mut self, stop: Stop) {
        self.stop = Some(stop.cause);
        self.again = stop.next == Next::TriesAgain;
        self.next = Some(stop.next);
    }

    pub(crate) fn stop_cause(&self, conn: &Db, key: &str) -> StopCause {
        self.stop
            .or_else(|| PlanLimit::stopped_until(conn, key).map(|_| StopCause::UsageLimit))
            .unwrap_or(StopCause::Unknown)
    }

    pub(crate) fn kept_stop(&self, conn: &Db, key: &str) -> Result<Stop, Failure> {
        let next = match self.kept_next() {
            Next::TriesAgain if !pass::Pass::is_active(conn, key)? => Next::AfterAPush,
            next @ (Next::TriesAgain | Next::AfterAPush | Next::WhenPrIsReady) => next,
        };
        Ok(Stop {
            cause: self.stop_cause(conn, key),
            next,
        })
    }

    fn kept_next(&self) -> Next {
        self.next.unwrap_or(if self.again {
            Next::TriesAgain
        } else {
            Next::AfterAPush
        })
    }

    pub(crate) fn running(
        &self,
        conn: &Db,
        key: &str,
        now: i64,
        state_dir: &StateDir,
    ) -> Result<String, Error> {
        let plan = Plan::load(conn, key)?;
        let pass = Running {
            step: self.step.clamp(1, 6) as usize,
            detail: &self.detail,
            waiting: &self.waiting,
            skips: &self.skips,
            minutes: (now - self.began) / 60,
        };
        Ok(LockBody::running(
            &pass,
            &plan,
            &Source::listed(conn, key, &self.session, state_dir)?,
            now,
        ))
    }

    fn finished_skips(
        &self,
        moves: &[(usize, i64)],
        comments: Option<usize>,
    ) -> Vec<(usize, String)> {
        let why: Vec<(usize, &str)> = self
            .skips
            .iter()
            .map(|(step, short)| (*step, short.as_str()))
            .collect();
        let pass = Pass { moves, skips: &why };
        let ending = Ending::Finished {
            last: STEPS.len(),
            comments: comments.unwrap_or_default(),
        };
        pass.steps(&[], &ending)
            .iter()
            .enumerate()
            .filter(|(_, step)| step["state"] == "skipped")
            .map(|(at, step)| (at + 1, step["why"].as_str().unwrap_or_default().to_string()))
            .collect()
    }

    pub(crate) fn finished(
        &self,
        conn: &Db,
        key: &str,
        now: i64,
        state_dir: &StateDir,
        off: &Off,
    ) -> Result<String, Error> {
        let plan = Plan::load(conn, key)?;
        self.finished_with_plan(conn, key, now, state_dir, off, &plan)
    }

    pub(crate) fn finished_with_plan(
        &self,
        conn: &Db,
        key: &str,
        now: i64,
        state_dir: &StateDir,
        off: &Off,
        plan: &Plan,
    ) -> Result<String, Error> {
        let comments = Runs::counted(conn, key)?;
        let (stop, no_approval) = match off {
            Off::Early(stop) => (Some(*stop), None),
            Off::Reviewed { no_approval, .. } => (None, *no_approval),
        };
        let early = stop.is_some();
        let skipped = if early {
            self.skips.clone()
        } else {
            let moves = Runs::moves(conn, key)?;
            self.finished_skips(&moves, comments)
        };
        let ended = Ended {
            head: &self.head,
            comments,
            skipped: &skipped,
            at: now,
            goes_on: PlanLimit::stopped_until(conn, key).filter(|_| early),
            no_approval,
        };
        let repos = Source::listed(conn, key, &self.session, state_dir)?;
        Ok(match stop {
            Some(stop) => {
                LockBody::stopped(self.step.clamp(1, 6) as usize, stop, &ended, plan, &repos)
            }
            None => LockBody::finished(&ended, plan, &repos),
        })
    }
}

#[cfg(test)]
#[path = "tests/lock.rs"]
mod tests;
