//! `prw checkout <repo> <pr>`: the PR's worktree, at the head its picture says, made if it is not there. It prints the
//! folder: the one place the fix is made.
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{checkouts, settings};
use prw_pr::engine::Ctx;

pub fn run(ctx: &Ctx, state_dir: &Path, repo: &str, number: u64) -> Result<PathBuf, Failure> {
    let key = crate::key_of(repo, number);
    let watched = settings::repo(state_dir, repo)
        .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
    let picture = ctx.picture(&key)?;
    if picture.branch.is_empty() {
        return Err(refused(format!(
            "{key} has no picture kept: no branch to check out"
        )));
    }
    let git = Git::find().map_err(usage)?;
    checkouts::ensure(
        &git,
        state_dir,
        &watched,
        number,
        &picture.branch,
        &picture.head,
    )
    .map_err(refused)
}
