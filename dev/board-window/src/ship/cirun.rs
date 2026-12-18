use super::cicheck::{
    CiOutcome, CiRunStatus, CiWorld, FIND_POLL_SECS, FIND_SECS, POLL_SECS, PUSH_TRIES,
    PUSH_WAIT_SECS, RUNNER_TRIES, RUNNER_WAIT_SECS, WAIT_SECS,
};
use super::short;
use crate::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CiRun {
    sha: String,
    branch: String,
    tree: String,
    old: Vec<String>,
    tries: u32,
    reruns: u32,
    rerun_at: Option<u64>,
    id: Option<String>,
    until: u64,
    due: u64,
}

impl CiRun {
    pub fn start(w: &dyn CiWorld, sha: &str, branch: &str, line: &str) -> Result<CiRun, Error> {
        let unread = |why: &str| Error::Unread(why.to_string());
        let tree = w
            .tree_of(sha)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| unread("commit tree not found"))?;
        let old = w
            .list_runs(sha, branch)
            .ok_or_else(|| unread("github actions unreachable"))?;
        w.say(line);
        Ok(CiRun {
            sha: sha.to_string(),
            branch: branch.to_string(),
            tree,
            old,
            tries: PUSH_TRIES,
            reruns: 0,
            rerun_at: None,
            id: None,
            until: 0,
            due: 0,
        })
    }

    pub fn look(&mut self, w: &dyn CiWorld) -> Option<CiOutcome> {
        if w.now() < self.due {
            return None;
        }
        let outcome = match self.push(w) {
            Ok(()) if self.tries > 0 => None,
            Ok(()) => self.outcome(w),
            Err(why) => Some(CiOutcome::Unavailable(format!(
                "could not push {}: {why}",
                self.branch
            ))),
        };
        self.due = w.now().saturating_add(self.pause());
        outcome
    }

    pub fn pause(&self) -> u64 {
        if self.tries > 0 {
            PUSH_WAIT_SECS
        } else if self.id.is_some() {
            POLL_SECS
        } else {
            FIND_POLL_SECS
        }
    }

    pub fn cancel(&mut self, w: &dyn CiWorld) {
        if let Some(id) = self.find(w) {
            w.cancel(&id);
        }
    }

    pub fn sha(&self) -> &str {
        &self.sha
    }

    fn push(&mut self, w: &dyn CiWorld) -> Result<(), Error> {
        if self.tries == 0 {
            return Ok(());
        }
        self.tries -= 1;
        match w.push_ref(&self.sha, &self.branch) {
            Ok(()) => {
                self.tries = 0;
                self.until = w.now().saturating_add(FIND_SECS);
                Ok(())
            }
            Err(_) if self.tries > 0 => Ok(()),
            refused => refused,
        }
    }

    fn outcome(&mut self, w: &dyn CiWorld) -> Option<CiOutcome> {
        let Some(id) = self.find(w) else {
            return self.late(w, "linux-check run did not start");
        };
        if let Some(at) = self.rerun_at {
            return self.again(w, &id, at);
        }
        match w.run_status(&id) {
            CiRunStatus::Green => Some(CiOutcome::Green {
                tree: self.tree.clone(),
            }),
            CiRunStatus::Red { bad, log } => Some(CiOutcome::Red { bad, log }),
            CiRunStatus::Runner { why, log } => self.runner_failed(w, &why, log),
            CiRunStatus::Other(why) => Some(CiOutcome::Unavailable(why)),
            CiRunStatus::Running => self.late(w, "linux-check timed out"),
        }
    }

    fn runner_failed(&mut self, w: &dyn CiWorld, why: &str, log: String) -> Option<CiOutcome> {
        if self.reruns >= RUNNER_TRIES {
            return Some(Self::runner_red(why, log));
        }
        self.reruns += 1;
        w.say(&format!(
            "  {} runner could not reach GitHub ({why}), the check runs again ({}/{RUNNER_TRIES})",
            short(&self.sha),
            self.reruns
        ));
        self.rerun_at = Some(w.now().saturating_add(RUNNER_WAIT_SECS));
        None
    }

    fn again(&mut self, w: &dyn CiWorld, id: &str, at: u64) -> Option<CiOutcome> {
        if w.now() < at {
            return None;
        }
        self.rerun_at = None;
        if w.rerun(id) {
            self.until = w.now().saturating_add(WAIT_SECS);
            return None;
        }
        Some(Self::runner_red(
            "GitHub did not start the run again",
            String::new(),
        ))
    }

    fn runner_red(why: &str, log: String) -> CiOutcome {
        CiOutcome::Red {
            bad: vec![format!("runner failure, {why}")],
            log,
        }
    }

    fn find(&mut self, w: &dyn CiWorld) -> Option<String> {
        if self.id.is_none() {
            let runs = w.list_runs(&self.sha, &self.branch)?;
            self.id = runs.into_iter().find(|id| !self.old.contains(id));
            if self.id.is_some() {
                self.until = w.now().saturating_add(WAIT_SECS);
            }
        }
        self.id.clone()
    }

    fn late(&self, w: &dyn CiWorld, why: &str) -> Option<CiOutcome> {
        (w.stopped() || w.now() >= self.until).then(|| CiOutcome::Unavailable(why.to_string()))
    }
}
