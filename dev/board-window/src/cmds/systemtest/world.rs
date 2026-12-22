use super::TestWorld;
use crate::cmds::branchrun::{BranchCalls, BranchCloud, BranchWorld};
use crate::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Real {
    cloud: BranchCloud,
    log: PathBuf,
}

impl Real {
    pub fn of(tools: &Path, folder: &Path, log: PathBuf) -> Self {
        let _ = log.parent().map(fs::create_dir_all);
        Self {
            cloud: BranchCloud::of(tools, folder),
            log,
        }
    }
}

impl BranchWorld for Real {
    fn cloud(&mut self) -> &mut dyn BranchCalls {
        &mut self.cloud
    }

    fn say(&mut self, line: &str) {
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log);
        let _ = file.and_then(|mut file| writeln!(file, "{line}"));
    }
}

impl TestWorld for Real {
    fn dirty(&mut self) -> Result<bool, Error> {
        let ran = self
            .cloud
            .git(&["status", "--porcelain", "--untracked-files=no"]);
        if ran.ok() {
            Ok(!ran.stdout.trim().is_empty())
        } else {
            Err(ran.error("status"))
        }
    }

    fn log(&mut self, job: &str) -> Result<String, Error> {
        self.cloud
            .api
            .log(job)?
            .ok_or_else(|| Error::Failed(format!("GitHub jobs/{job}/logs: HTTP 404")))
    }

    fn keep_logs(&mut self, logs: &str) {
        let _ = fs::write(self.log.with_extension("out"), logs);
    }
}
