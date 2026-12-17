use super::short;
use crate::error::Error;

pub const WORKFLOW: &str = "linux-check.yml";
pub const TRAIN_BRANCH: &str = "ci/check/train";
pub const SHIP_BRANCH: &str = "ci/check/ship";
pub const REPLAY_BRANCH: &str = "ci/check/replay";
pub const FIND_SECS: u64 = 120;
pub const WAIT_SECS: u64 = 35 * 60;
pub const POLL_SECS: u64 = 15;
pub const FIND_POLL_SECS: u64 = 10;
pub const PUSH_WAIT_SECS: u64 = 5;
const PUSH_TRIES: u32 = 3;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CiRunStatus {
    Running,
    Green,
    Red { bad: Vec<String>, log: String },
    Other(String),
}

pub trait CiWorld {
    fn tree_of(&self, sha: &str) -> Option<String>;
    fn push_ref(&self, sha: &str, branch: &str) -> Result<(), Error>;
    fn list_runs(&self, sha: &str) -> Option<Vec<String>>;
    fn run_status(&self, run_id: &str) -> CiRunStatus;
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

    pub fn run(w: &dyn CiWorld, sha: &str) -> CiOutcome {
        let branch = if w.train_in_flight() {
            SHIP_BRANCH
        } else {
            TRAIN_BRANCH
        };
        let outcome = Self::run_on(w, sha, branch);
        if let CiOutcome::Green { tree } = &outcome {
            let _ = w.record_checked(sha, tree);
        }
        outcome
    }

    pub fn quick(w: &dyn CiWorld, sha: &str) -> CiOutcome {
        Self::run_on(w, sha, REPLAY_BRANCH)
    }

    fn run_on(w: &dyn CiWorld, sha: &str, branch: &str) -> CiOutcome {
        let span = tracing::info_span!("ci", sha = short(sha), result = tracing::field::Empty,);
        let outcome = span.in_scope(|| Self::pushed(w, sha, branch));
        let result = match &outcome {
            CiOutcome::Green { .. } => "green",
            CiOutcome::Red { .. } => "red",
            CiOutcome::Unavailable(_) => "unavailable",
        };
        span.record("result", result);
        match &outcome {
            CiOutcome::Unavailable(why) => {
                w.say(&format!(
                    "  Linux CI unavailable: {why} ({} is checked on this Mac)",
                    short(sha)
                ));
                let streak = w.unavailable_streak().saturating_add(1);
                w.record_unavailable(streak, why);
            }
            CiOutcome::Green { .. } | CiOutcome::Red { .. } => w.clear_unavailable(),
        }
        outcome
    }

    fn pushed(w: &dyn CiWorld, sha: &str, branch: &str) -> CiOutcome {
        let Some(tree) = w.tree_of(sha).filter(|t| !t.is_empty()) else {
            return CiOutcome::Unavailable("commit tree not found".to_string());
        };
        let Some(old) = w.list_runs(sha) else {
            return CiOutcome::Unavailable("github actions unreachable".to_string());
        };
        w.say(&format!("  {} pushes to Linux CI ({branch})", short(sha)));
        if let Err(why) = Self::push(w, sha, branch) {
            return CiOutcome::Unavailable(format!("could not push {branch}: {why}"));
        }
        Self::watch(w, sha, &tree, &old)
    }

    fn push(w: &dyn CiWorld, sha: &str, branch: &str) -> Result<(), Error> {
        for _ in 1..PUSH_TRIES {
            if w.push_ref(sha, branch).is_ok() {
                return Ok(());
            }
            w.sleep(PUSH_WAIT_SECS);
        }
        w.push_ref(sha, branch)
    }

    fn watch(w: &dyn CiWorld, sha: &str, tree: &str, old: &[String]) -> CiOutcome {
        let Some(run_id) = Self::find_run(w, sha, old) else {
            return CiOutcome::Unavailable("linux-check run did not start".to_string());
        };
        let until = w.now().saturating_add(WAIT_SECS);
        loop {
            match w.run_status(&run_id) {
                CiRunStatus::Green => {
                    return CiOutcome::Green {
                        tree: tree.to_string(),
                    };
                }
                CiRunStatus::Red { bad, log } => return CiOutcome::Red { bad, log },
                CiRunStatus::Other(why) => return CiOutcome::Unavailable(why),
                CiRunStatus::Running => {}
            }
            if w.stopped() || w.now() >= until {
                return CiOutcome::Unavailable("linux-check timed out".to_string());
            }
            w.sleep(POLL_SECS);
        }
    }

    fn find_run(w: &dyn CiWorld, sha: &str, old: &[String]) -> Option<String> {
        let until = w.now().saturating_add(FIND_SECS);
        loop {
            if let Some(runs) = w.list_runs(sha) {
                if let Some(id) = runs.into_iter().find(|r| !old.contains(r)) {
                    return Some(id);
                }
            }
            if w.stopped() || w.now() >= until {
                return None;
            }
            w.sleep(FIND_POLL_SECS);
        }
    }
}
