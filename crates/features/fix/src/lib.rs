//! Fixing, owned by the fix session (kind fix, pr-fix): started for a PR's open findings and teammates' comments when
//! Auto-fix is on, after its owner before it had 10 minutes. Here are its words (`prw settled`, `prw your-call` ...), the
//! card's presses (Send, the Auto-fix switch, Tell, a comment's Mark and Post) and what the app does after each check.
mod act;
pub mod autofix;
pub mod claim;
pub mod comments;
mod finding;
pub mod hand;
pub mod holder;
pub mod items;
mod message;
mod nudge;
pub mod press;
pub mod report;
pub mod settled;
pub use prw_sessions::tell;
pub mod taken;
pub mod thread;
mod unblocked;

use std::path::Path;

use prw_core::check::Place;
use prw_core::git::Git;
use prw_core::table::Registry;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;

/// Auto-fix acts at each check, in its turn among the switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Fix, act::run);
}

/// The job the fix session runs on `key` (its id), or why none runs.
pub fn fix_job(ctx: &Ctx, key: &str) -> Result<String, Failure> {
    let kept = PullRequest::load(ctx, key)?.into_kept();
    if kept.job.starts_with("fix-") {
        Ok(kept.job)
    } else {
        Err(refused(format!(
            "no fix job runs on {key}: it is {}",
            ctx.word(&kept.state)
        )))
    }
}

/// Where a fix is: the folder named, else the folder the word runs in. It must be a worktree.
pub fn place(folder: Option<&str>) -> Result<String, Failure> {
    let there = match folder {
        Some(folder) => Path::new(folder).to_path_buf(),
        None => std::env::current_dir().unwrap_or_default(),
    };
    if there.join(".git").exists() {
        Ok(there.display().to_string())
    } else {
        Err(refused(format!(
            "say where the fix is: {} is no worktree (--folder <path>)",
            there.display()
        )))
    }
}

/// A fix of code is staged in `folder` (a worktree): the mark "fixed locally" waits for it.
pub fn staged(folder: &str) -> Result<(), Failure> {
    let git = Git::find().map_err(usage)?;
    if git
        .run(Path::new(folder), &["diff", "--cached", "--quiet"])
        .is_ok()
    {
        return Err(refused(format!(
            "nothing is staged in {folder}: `git add` the fix first ({})",
            prw_push::nopush::NO_STAGE
        )));
    }
    Ok(())
}
