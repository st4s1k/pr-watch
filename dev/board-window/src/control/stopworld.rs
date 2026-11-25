// Stop's world, for real (the twin of runner/ts/stopworld.mjs): the processes alive, the runners' Claude sessions (ps), git in the
// build folders and the lock on origin (originlock.rs). Git runs through the queue's own runner (a 60 s limit, PR_WATCH_REPO).
// `Branch::keep_work` (queue/branch.rs) is the build loop's too, before each build (loops/buildworld.rs), and the fix folder's (ship/world.rs).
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

/// What the end of a Stop needs of the world
pub trait Ends {
    /// Whether a process runs by this pid
    fn alive(&self, pid: i32) -> bool;
    /// The runners' Claude sessions still alive (sessions/*.pid); each pid file is gone
    fn sessions(&self) -> Vec<i32>;
    /// What `dir` has uncommitted, on a new branch stopped/<name>-<time>: the branch and whether it worked; none when there is no
    /// folder or nothing to keep
    fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Option<(String, bool)>;
    /// The lock on origin let go (another Mac may build)
    fn free_origin(&self);
    /// A work folder: <the clone's parent, or PR_WATCH_WORK>/<name>
    fn work(&self, name: &str) -> PathBuf;
    fn move_home(&self) -> Result<Vec<String>, Error>;
    fn tray_again(&self);
    /// The time now (the wait can take minutes)
    fn now(&self) -> Zoned;
}

/// The real one, for this tools folder
pub struct RealEnds<'a> {
    pub tools: &'a Path,
}

impl RealEnds<'_> {
    /// Whether the command is a runner's session ("claude -p " or "agy -p " at its start or after a "/"), and its pid ran at least as
    /// long as its file is old (less 2 s): a pid used again later is someone else's
    pub fn ours(command: &str, ran_secs: u64, file_age_secs: u64) -> bool {
        let session = ["claude -p ", "agy -p "].iter().any(|word| {
            command
                .match_indices(word)
                .any(|(at, _)| at == 0 || command[..at].ends_with('/'))
        });
        session && ran_secs + 2 >= file_age_secs
    }

    /// `file`'s pid still is the runner's session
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
    fn sessions(&self) -> Vec<i32> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(DevHome::of(&self.tools).join("sessions"))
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
    fn keep_work(&self, dir: &Path, name: &str, why: &str) -> Option<(String, bool)> {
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
        let Some(mv) = DevMove::of(self.tools).filter(|_| DevMove::may_run(self.tools, &RealTmux))
        else {
            return Ok(vec![]);
        };
        let mut lines = mv.run()?;
        Exclude::waiting(&mv.repo, mv.pending());
        if !lines.is_empty() {
            if let Err(e) = GitHooks::install(self.tools) {
                lines.push(format!("the git hooks did not link to the new folder: {e}"));
            }
            LaunchAgent::rewrite(self.tools);
        }
        Ok(lines)
    }
    fn tray_again(&self) {
        LaunchAgent::kick(self.tools);
    }
}
