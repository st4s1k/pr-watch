//! A rebase in a PR's worktree: git does it with `rerere`, which replays a resolution it has seen; what it cannot
//! replay stops the rebase with the files, left as they are for the conflict session.
use std::path::Path;

use prw_core::git::{said, Git};
use prw_push::stopped::Stopped;

use crate::Error;

/// The commits `--continue` may take one after another.
const MOST: usize = 100;

/// How a rebase ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Attempt {
    Clean,
    /// Stopped with these files in conflict.
    Stopped(Vec<String>),
}

impl Attempt {
    /// Rebase the worktree's HEAD onto `upstream`; with `since`, only the commits after it (a PR built on another's old
    /// head).
    pub fn start(
        git: &Git,
        folder: &Path,
        upstream: &str,
        since: Option<&str>,
    ) -> Result<Attempt, Error> {
        let mut args = vec![
            "-c",
            "rerere.enabled=true",
            "-c",
            "rerere.autoupdate=true",
            "-c",
            "core.editor=true",
            "rebase",
            "--quiet",
        ];
        match since {
            Some(since) => args.extend(["--onto", upstream, since]),
            None => args.push(upstream),
        }
        match git.run(folder, &args) {
            Ok(_) => Ok(Attempt::Clean),
            Err(_) if git.rebasing(folder) => Self::carry_on(git, folder),
            Err(why) => Err(Error::Git(said(why))),
        }
    }

    /// Continue a stopped rebase while git has nothing in conflict (a replayed resolution); the files when it has.
    pub fn carry_on(git: &Git, folder: &Path) -> Result<Attempt, Error> {
        for _ in 0..MOST {
            if !git.rebasing(folder) {
                return Ok(Attempt::Clean);
            }
            let files = Stopped(folder).unmerged(git)?;
            if !files.is_empty() {
                return Ok(Attempt::Stopped(files));
            }
            let more = git.run(folder, &["-c", "core.editor=true", "rebase", "--continue"]);
            if let Err(why) = more {
                if git.rebasing(folder) && Stopped(folder).unmerged(git)?.is_empty() {
                    return Err(Error::Git(said(why)));
                }
            }
        }
        Err(Error::NotEnded)
    }
}
