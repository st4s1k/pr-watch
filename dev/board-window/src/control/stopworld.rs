use super::originlock::Origin;
use super::RealTmux;
use crate::cmds::devhome::DevHome;
use crate::cmds::devmove::DevMove;
use crate::cmds::devsetup::agent::LaunchAgent;
use crate::cmds::devsetup::exclude::Exclude;
use crate::cmds::files;
use crate::error::Error;
use crate::githooks::GitHooks;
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
    fn move_home(&self) -> Result<Vec<String>, Error>;
    fn tray_again(&self);
    fn now(&self) -> Zoned;
    fn legacy_tmux_sessions(&self) -> Vec<String> {
        Vec::new()
    }
    fn kill_legacy_tmux(&self, _name: &str) {}
    fn drain_legacy_tmux(&self) -> Vec<String> {
        Vec::new()
    }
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
    fn move_home(&self) -> Result<Vec<String>, Error> {
        let m = super::mux(self.tools);
        let Some(mv) = DevMove::of(self.tools).filter(|_| DevMove::may_run(self.tools, m.as_ref()))
        else {
            return Ok(vec![]);
        };
        let mut lines = mv.run()?;
        Exclude::waiting(&mv.repo, mv.pending());
        if !lines.is_empty() {
            if let Err(e) = GitHooks::install(self.tools) {
                lines.push(format!("the git hooks did not link to the new folder: {e}"));
            }
            if let Err(why) = LaunchAgent::rewrite(self.tools) {
                lines.push(format!("the start-at-login file was not written: {why}"));
            }
        }
        Ok(lines)
    }
    fn tray_again(&self) {
        LaunchAgent::kick(self.tools);
    }
    fn legacy_tmux_sessions(&self) -> Vec<String> {
        if super::active_tmux() {
            return Vec::new();
        }
        let state = DevHome::of(self.tools).join("state");
        super::tmux::legacy_tmux_sessions_on(&state, &RealTmux)
    }
    fn kill_legacy_tmux(&self, name: &str) {
        if !super::active_tmux() {
            use super::Tmux;
            RealTmux.kill(name);
        }
    }
    fn drain_legacy_tmux(&self) -> Vec<String> {
        if super::active_tmux() {
            return Vec::new();
        }
        let state = DevHome::of(self.tools).join("state");
        let stamp = self.now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
        super::drain_legacy_tmux_on(&state, &RealTmux, &stamp)
    }
}
