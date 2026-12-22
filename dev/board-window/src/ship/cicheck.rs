use super::cirun::CiRun;
use super::short;
use super::underway::{CiStart, NotStarted, UnderWay};
use crate::error::Error;
use std::ops::Deref;

pub const WORKFLOW: &str = "linux-check.yml";
pub const BRANCHES: &str = "ci/check/";
pub const TRAIN_BRANCH: &str = "ci/check/train";
pub const SHIP_BRANCH: &str = "ci/check/ship";
pub const OWN_BRANCHES: [&str; 2] = ["ci/check/own-1", "ci/check/own-2"];
pub const FIND_SECS: u64 = 120;
pub const WAIT_SECS: u64 = 35 * 60;
pub const POLL_SECS: u64 = 15;
pub const FIND_POLL_SECS: u64 = 10;
pub const PUSH_WAIT_SECS: u64 = 5;
pub const PUSH_TRIES: u32 = 3;
pub const RUNNER_TRIES: u32 = 3;
pub const RUNNER_WAIT_SECS: u64 = 120;
pub const UNAVAILABLE_FILE: &str = "ci-unavailable.json";
pub const UNAVAILABLE_LIMIT: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CiUnavailable {
    pub streak: u32,
    pub why: String,
    pub time: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CiOutcome {
    Green { tree: String },
    Red { bad: Vec<String>, log: String },
    Unavailable(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunCancelled;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CiRunStatus {
    Running,
    Green,
    Red { bad: Vec<String>, log: String },
    Runner { why: String, log: String },
    Other(String),
}

pub trait CiWorld {
    fn tree_of(&self, sha: &str) -> Option<String>;
    fn push_ref(&self, sha: &str, branch: &str) -> Result<(), Error>;
    fn list_runs(&self, sha: &str, branch: &str) -> Option<Vec<String>>;
    fn run_status(&self, run_id: &str) -> CiRunStatus;
    fn cancel(&self, run_id: &str);
    fn rerun(&self, run_id: &str) -> bool;
    fn record_checked(&self, sha: &str, tree: &str) -> bool;
    fn sleep(&self, seconds: u64);
    fn now(&self) -> u64;
    fn stopped(&self) -> bool;
    fn say(&self, line: &str);
    fn train_in_flight(&self) -> bool {
        false
    }
    fn unavailable_streak(&self) -> u32 {
        0
    }
    fn record_unavailable(&self, _streak: u32, _why: &str) {}
    fn clear_unavailable(&self) {}
}

pub struct CiCheck;

impl CiCheck {
    pub fn checked_ref_of(sha: &str) -> String {
        format!("refs/ci-checked/{}", short(sha))
    }

    pub fn start<'a, W>(world: W, sha: &str, stop: &dyn Fn() -> bool) -> CiStart<'a>
    where
        W: Deref<Target: CiWorld + Sized> + 'a,
    {
        let branch = if world.train_in_flight() {
            SHIP_BRANCH
        } else {
            TRAIN_BRANCH
        };
        let line = format!("  {} pushes to Linux CI ({branch})", short(sha));
        Ok(Box::new(UnderWay::start(world, sha, branch, &line, stop)?))
    }

    pub fn finished(
        start: CiStart<'_>,
        stop: &dyn Fn() -> bool,
    ) -> Result<CiOutcome, RunCancelled> {
        match start {
            Ok(run) => run.finish(stop),
            Err(NotStarted::Unavailable(why)) => Ok(CiOutcome::Unavailable(why)),
            Err(NotStarted::Cancelled) => Err(RunCancelled),
        }
    }

    pub fn own_start(w: &dyn CiWorld, sha: &str, branch: &str) -> Option<CiRun> {
        let line = format!(
            "  {} is checked alone while it waits ({branch})",
            short(sha)
        );
        CiRun::start(w, sha, branch, &line).ok()
    }

    pub fn own_look(w: &dyn CiWorld, run: &mut CiRun) -> Option<CiOutcome> {
        let outcome = run.look(w)?;
        Self::record(w, run.sha(), &outcome);
        Some(outcome)
    }

    pub fn settled(run: Result<CiOutcome, RunCancelled>) -> CiOutcome {
        run.unwrap_or_else(|RunCancelled| {
            CiOutcome::Unavailable("the check was stopped".to_string())
        })
    }

    pub(super) fn record(w: &dyn CiWorld, sha: &str, outcome: &CiOutcome) {
        if let CiOutcome::Green { tree } = outcome {
            let _ = w.record_checked(sha, tree);
        }
    }
}
