use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use serde::{Deserialize, Serialize};

use crate::lockbody::{Ended, LockBody, Running};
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

#[derive(Clone, Copy)]
pub enum Off {
    Early,
    Reviewed(Option<&'static str>),
}

impl Off {
    fn early(self) -> bool {
        matches!(self, Self::Early)
    }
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
}

impl Lock {
    pub fn get(conn: &Connection, key: &str) -> Result<Option<Lock>, Failure> {
        Note::read(conn, LOCK, key)
    }

    pub fn all(conn: &Connection) -> Result<Vec<(String, Lock)>, Failure> {
        Ok(keep::Keep::on(conn)
            .notes(LOCK)?
            .into_iter()
            .filter_map(|(key, value)| Some((key, serde_json::from_str(&value).ok()?)))
            .collect())
    }

    pub fn put(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        Note::write(conn, LOCK, key, self)
    }

    pub fn del(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(LOCK, key)
    }

    pub(crate) fn running(
        &self,
        conn: &Connection,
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
            &Source::all(state_dir),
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
        conn: &Connection,
        key: &str,
        now: i64,
        state_dir: &StateDir,
        off: Off,
    ) -> Result<String, Error> {
        let plan = Plan::load(conn, key)?;
        let comments = Runs::counted(conn, key)?;
        let early = off.early();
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
            no_approval: match off {
                Off::Reviewed(why) => why,
                Off::Early => None,
            },
        };
        let repos = Source::all(state_dir);
        Ok(if early {
            LockBody::stopped(self.step.clamp(1, 6) as usize, &ended, &plan, &repos)
        } else {
            LockBody::finished(&ended, &plan, &repos)
        })
    }
}
