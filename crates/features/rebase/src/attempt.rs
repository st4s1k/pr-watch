//! A rebase in a PR's worktree: git does it with `rerere`, which replays a resolution it has seen; what it cannot
//! replay stops the rebase with the files, left as they are for the conflict session.
use std::path::Path;

use prw_core::git::{said, Git};

/// The commits `--continue` may take one after another.
const MOST: usize = 100;

/// How a rebase ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Attempt {
    Clean,
    /// Stopped with these files in conflict.
    Stopped(Vec<String>),
}

/// The files in conflict now.
pub fn unmerged(git: &Git, folder: &Path) -> Result<Vec<String>, String> {
    let files = git
        .run(folder, &["diff", "--name-only", "--diff-filter=U"])
        .map_err(said)?;
    Ok(files.lines().map(String::from).collect())
}

/// Rebase the worktree's HEAD onto `upstream`; with `since`, only the commits after it (a PR built on another's old
/// head). A stale stopped rebase is given up first.
pub fn start(
    git: &Git,
    folder: &Path,
    upstream: &str,
    since: Option<&str>,
) -> Result<Attempt, String> {
    if git.rebasing(folder) {
        let _ = git.run(folder, &["rebase", "--abort"]);
    }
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
        Err(_) if git.rebasing(folder) => carry_on(git, folder),
        Err(why) => Err(said(why)),
    }
}

/// Continue a stopped rebase while git has nothing in conflict (a replayed resolution); the files when it has.
pub fn carry_on(git: &Git, folder: &Path) -> Result<Attempt, String> {
    for _ in 0..MOST {
        if !git.rebasing(folder) {
            return Ok(Attempt::Clean);
        }
        let files = unmerged(git, folder)?;
        if !files.is_empty() {
            return Ok(Attempt::Stopped(files));
        }
        let more = git.run(folder, &["-c", "core.editor=true", "rebase", "--continue"]);
        if let Err(why) = more {
            if git.rebasing(folder) && unmerged(git, folder)?.is_empty() {
                return Err(said(why));
            }
        }
    }
    Err("the rebase did not end".into())
}
