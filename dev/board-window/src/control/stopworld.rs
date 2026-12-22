use super::originlock::Origin;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::error::Error;
use crate::queue::Queue;
use crate::reader::procs::run_of;
use crate::reader::sessions::work_of;
use jiff::Zoned;
use std::path::{Path, PathBuf};

pub trait Ends {
    fn alive(&self, pid: i32) -> bool;
    fn ours(&self, file: &Path, pid: i32) -> bool;
    fn sessions(&self) -> Vec<i32>;
    fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Result<Option<String>, Error>;
    fn free_origin(&self);
    fn work(&self, name: &str) -> PathBuf;
    fn now(&self) -> Zoned;
}

pub struct RealEnds<'a> {
    pub tools: &'a Path,
}

impl RealEnds<'_> {
    pub fn ours(command: &str, ran_secs: u64, file_age_secs: u64) -> bool {
        let session = ["claude -p ", "agy -p "].iter().any(|word| {
            command
                .match_indices(word)
                .any(|(at, _)| at == 0 || command[..at].ends_with('/'))
        });
        session && ran_secs + 2 >= file_age_secs
    }

    pub(crate) fn still_ours(file: &Path, pid: i32) -> bool {
        let Some((ran, command)) = run_of(&pid.to_string()) else {
            return false;
        };
        let age = std::fs::metadata(file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map_or(0, |d| d.as_secs());
        Self::ours(&command, ran, age)
    }
}

impl Ends for RealEnds<'_> {
    fn alive(&self, pid: i32) -> bool {
        files::alive(pid)
    }
    fn ours(&self, file: &Path, pid: i32) -> bool {
        Self::still_ours(file, pid)
    }
    fn sessions(&self) -> Vec<i32> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(DevHome::of(self.tools).join("sessions"))
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.retain(|f| f.extension().is_some_and(|e| e == "pid"));
        files.sort();
        let mut left = vec![];
        for file in files {
            let pid = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| t.trim().parse::<i32>().ok());
            if let Some(pid) = pid.filter(|pid| Self::still_ours(&file, *pid)) {
                left.push(pid);
            }
            let _ = std::fs::remove_file(&file);
        }
        left
    }
    fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Result<Option<String>, Error> {
        Queue::at(self.tools).branch.keep_work(dir, name, why)
    }
    fn free_origin(&self) {
        Origin::real(self.tools).let_go();
    }
    fn work(&self, name: &str) -> PathBuf {
        work_of(self.tools).join(name)
    }
    fn now(&self) -> Zoned {
        Zoned::now()
    }
}
