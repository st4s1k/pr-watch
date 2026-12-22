use super::TestWorld;
use crate::actionsapi::{ActionsApi, EndedRun};
use crate::error::Error;
use crate::queue::ran::Ran;
use crate::queue::Queue;
use crate::signals::Signals;
use crate::testsjob::actions;
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct Real {
    folder: PathBuf,
    queue: Queue,
    api: ActionsApi,
    log: PathBuf,
}

impl Real {
    pub fn of(tools: &Path, folder: &Path, log: PathBuf) -> Self {
        let _ = log.parent().map(fs::create_dir_all);
        Self {
            folder: folder.to_path_buf(),
            queue: Queue::at(tools),
            api: ActionsApi::new(),
            log,
        }
    }

    fn git(&self, args: &[&str]) -> Ran {
        self.queue.branch.run(&self.folder, args, "")
    }
}

impl TestWorld for Real {
    fn head(&mut self) -> Result<String, Error> {
        let ran = self.git(&["rev-parse", "--verify", "-q", "HEAD"]);
        if ran.ok() {
            Ok(ran.stdout.trim().to_string())
        } else {
            Err(Error::Failed("the folder has no commit".to_string()))
        }
    }

    fn dirty(&mut self) -> Result<bool, Error> {
        let ran = self.git(&["status", "--porcelain", "--untracked-files=no"]);
        if ran.ok() {
            Ok(!ran.stdout.trim().is_empty())
        } else {
            Err(ran.error("status"))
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

    fn dispatch(&mut self, branch: &str, system: &str, tests: &str) -> Result<(), Error> {
        let inputs = json!({ "system": system, "tests": tests });
        self.api.dispatch(actions::WORKFLOW, branch, &inputs)
    }

    fn runs(&mut self, workflow: &str, sha: &str, branch: &str) -> Result<Vec<String>, Error> {
        self.api.runs(workflow, sha, branch)
    }

    fn ended(&mut self, run: &str) -> Result<Option<EndedRun>, Error> {
        self.api.ended(run)
    }

    fn log(&mut self, job: &str) -> Result<String, Error> {
        self.api
            .log(job)?
            .ok_or_else(|| Error::Failed(format!("GitHub jobs/{job}/logs: HTTP 404")))
    }

    fn keep_logs(&mut self, logs: &str) {
        let _ = fs::write(self.log.with_extension("out"), logs);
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

    fn say(&mut self, line: &str) {
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log);
        let _ = file.and_then(|mut file| writeln!(file, "{line}"));
    }
}
