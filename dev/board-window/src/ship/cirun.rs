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
    joined: bool,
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
        let runs = w
            .list_runs(sha, branch)
            .ok_or_else(|| unread("github actions unreachable"))?;
        w.say(line);
        Ok(CiRun {
            sha: sha.to_string(),
            branch: branch.to_string(),
            tree,
            joined: false,
            tries: PUSH_TRIES,
            reruns: 0,
            rerun_at: None,
            id: runs.into_iter().next(),
            until: 0,
            due: 0,
        })
    }

    pub fn look(&mut self, w: &dyn CiWorld) -> Option<CiOutcome> {
        if w.now() < self.due {
            return None;
        }
        let outcome = match self.begin(w) {
            None => None,
            Some(Ok(())) if w.now() < self.due => None,
            Some(Ok(())) => self.outcome(w),
            Some(Err(why)) => Some(CiOutcome::Unavailable(why.to_string())),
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
        if self.tries > 0 {
            return;
        }
        if let Some(id) = self.find(w) {
            w.cancel(&id);
        }
    }

    pub fn sha(&self) -> &str {
        &self.sha
    }

    pub fn begin(&mut self, w: &dyn CiWorld) -> Option<Result<(), Error>> {
        if self.tries == 0 {
            return Some(Ok(()));
        }
        self.tries -= 1;
        let begun = match self.id.clone() {
            Some(id) => self.take_up(w, &id),
            None => w
                .push_ref(&self.sha, &self.branch)
                .map_err(|why| Error::Refused(format!("could not push {}: {why}", self.branch))),
        };
        match begun {
            Ok(()) => {
                self.tries = 0;
                self.wait_from_now(w);
                Some(Ok(()))
            }
            Err(_) if self.tries > 0 => None,
            refused => Some(refused),
        }
    }

    pub fn wait_from_now(&mut self, w: &dyn CiWorld) {
        let wait = if self.id.is_some() {
            WAIT_SECS
        } else {
            FIND_SECS
        };
        self.until = w.now().saturating_add(wait);
    }

    fn take_up(&mut self, w: &dyn CiWorld, id: &str) -> Result<(), Error> {
        match w.run_status(id) {
            CiRunStatus::Green => Ok(()),
            CiRunStatus::Running => {
                self.joined = true;
                Ok(())
            }
            CiRunStatus::Red { .. } | CiRunStatus::Runner { .. } | CiRunStatus::Other(_) => {
                self.restart(w, id)
            }
        }
    }

    fn restart(&mut self, w: &dyn CiWorld, id: &str) -> Result<(), Error> {
        if !w.rerun(id) {
            return Err(Error::Refused(
                "GitHub did not start the run again".to_string(),
            ));
        }
        self.wait_from_now(w);
        self.due = w.now().saturating_add(POLL_SECS);
        Ok(())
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
            CiRunStatus::Other(_) if self.joined => {
                self.joined = false;
                let refused = self.restart(w, &id).err()?;
                Some(CiOutcome::Unavailable(refused.to_string()))
            }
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
        let refused = self.restart(w, id).err()?;
        Some(Self::runner_red(&refused.to_string(), String::new()))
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
            self.id = runs.into_iter().next();
            if self.id.is_some() {
                self.wait_from_now(w);
            }
        }
        self.id.clone()
    }

    fn late(&self, w: &dyn CiWorld, why: &str) -> Option<CiOutcome> {
        (w.stopped() || w.now() >= self.until).then(|| CiOutcome::Unavailable(why.to_string()))
    }
}
