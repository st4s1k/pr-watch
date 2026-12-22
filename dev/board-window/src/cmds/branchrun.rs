use crate::actionsapi::{ActionsApi, EndedRun};
use crate::error::Error;
use crate::queue::ran::Ran;
use crate::queue::Queue;
use crate::signals::Signals;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FIND: u64 = 120;
const FIND_EVERY: u64 = 10;
const POLL: u64 = 20;

pub trait BranchCalls {
    fn head(&mut self) -> Result<String, Error>;
    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error>;
    fn drop_branch(&mut self, branch: &str) -> Result<(), Error>;
    fn dispatch(&mut self, workflow: &str, branch: &str, inputs: &Value) -> Result<(), Error>;
    fn runs(&mut self, workflow: &str, sha: &str, branch: &str) -> Result<Vec<String>, Error>;
    fn ended(&mut self, run: &str) -> Result<Option<EndedRun>, Error>;
    fn cancel(&mut self, run: &str);
    fn stopped(&mut self) -> bool;
    fn pause(&mut self, seconds: u64);
    fn now(&mut self) -> u64;
}

pub trait BranchWorld {
    fn cloud(&mut self) -> &mut dyn BranchCalls;
    fn say(&mut self, line: &str);
}

pub enum Start {
    ByPush,
    Dispatched(Value),
}

pub struct BranchRun<'a> {
    pub workflow: &'a str,
    pub branch: &'a str,
    pub start: Start,
    pub speaker: &'a str,
}

pub enum Watched {
    Ended(EndedRun),
    Stopped,
    TimedOut { unread: Option<Error> },
}

impl BranchRun<'_> {
    pub fn with_run<W: BranchWorld + ?Sized, T>(
        &self,
        w: &mut W,
        sha: &str,
        work: impl FnOnce(&mut W, &str) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let done = self.started(w.cloud(), sha).and_then(|run| work(w, &run));
        if let Err(why) = w.cloud().drop_branch(self.branch) {
            let Self {
                speaker, branch, ..
            } = self;
            w.say(&format!(
                "{speaker}branch {branch} is still on GitHub: {why}"
            ));
        }
        done
    }

    fn started(&self, cloud: &mut dyn BranchCalls, sha: &str) -> Result<String, Error> {
        let old = cloud.runs(self.workflow, sha, self.branch)?;
        cloud.push(sha, self.branch)?;
        if let Start::Dispatched(inputs) = &self.start {
            cloud.dispatch(self.workflow, self.branch, inputs)?;
        }
        self.found(cloud, sha, &old)
    }

    fn found(
        &self,
        cloud: &mut dyn BranchCalls,
        sha: &str,
        old: &[String],
    ) -> Result<String, Error> {
        let until = cloud.now() + FIND;
        loop {
            let missing = match cloud.runs(self.workflow, sha, self.branch) {
                Ok(runs) => match runs.into_iter().find(|run| !old.contains(run)) {
                    Some(run) => return Ok(run),
                    None => Error::Failed("the run did not start".to_string()),
                },
                Err(why) => why,
            };
            if cloud.stopped() || cloud.now() >= until {
                return Err(missing);
            }
            cloud.pause(FIND_EVERY);
        }
    }
}

pub fn watched<W: BranchWorld + ?Sized>(
    w: &mut W,
    run: &str,
    until: u64,
    mut first_unread: impl FnMut(&mut W, &Error),
) -> Watched {
    let mut unread = None;
    loop {
        if w.cloud().stopped() {
            w.cloud().cancel(run);
            return Watched::Stopped;
        }
        match w.cloud().ended(run) {
            Ok(Some(ended)) => return Watched::Ended(ended),
            Ok(None) => unread = None,
            Err(why) => {
                if unread.is_none() {
                    first_unread(w, &why);
                }
                unread = Some(why);
            }
        }
        if w.cloud().now() + POLL > until {
            w.cloud().cancel(run);
            return Watched::TimedOut { unread };
        }
        w.cloud().pause(POLL);
    }
}

pub struct BranchCloud {
    folder: PathBuf,
    queue: Queue,
    pub api: ActionsApi,
}

impl BranchCloud {
    pub fn of(tools: &Path, folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            queue: Queue::at(tools),
            api: ActionsApi::new(),
        }
    }

    pub fn git(&self, args: &[&str]) -> Ran {
        self.queue.branch.run(&self.folder, args, "")
    }
}

impl BranchCalls for BranchCloud {
    fn head(&mut self) -> Result<String, Error> {
        let ran = self.git(&["rev-parse", "--verify", "-q", "HEAD"]);
        if ran.ok() {
            Ok(ran.stdout.trim().to_string())
        } else {
            Err(Error::Failed("the folder has no commit".to_string()))
        }
    }

    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error> {
        let target = format!("{sha}:refs/heads/{branch}");
        let ran = self.git(&["push", "-q", "origin", &target, "--force"]);
        if ran.ok() {
            Ok(())
        } else {
            Err(ran.error("push"))
        }
    }

    fn drop_branch(&mut self, branch: &str) -> Result<(), Error> {
        let ran = self.git(&["push", "-q", "origin", "--delete", branch]);
        if ran.ok() || ran.stderr.contains("remote ref does not exist") {
            Ok(())
        } else {
            Err(ran.error("push --delete"))
        }
    }

    fn dispatch(&mut self, workflow: &str, branch: &str, inputs: &Value) -> Result<(), Error> {
        self.api.dispatch(workflow, branch, inputs)
    }

    fn runs(&mut self, workflow: &str, sha: &str, branch: &str) -> Result<Vec<String>, Error> {
        self.api.runs(workflow, sha, branch)
    }

    fn ended(&mut self, run: &str) -> Result<Option<EndedRun>, Error> {
        self.api.ended(run)
    }

    fn cancel(&mut self, run: &str) {
        let _ = self.api.cancel(run);
    }

    fn stopped(&mut self) -> bool {
        Signals::seen() != 0
    }

    fn pause(&mut self, seconds: u64) {
        for _ in 0..seconds {
            if self.stopped() {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn now(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}
