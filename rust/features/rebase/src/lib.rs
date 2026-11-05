//! Behind main and conflicts. Behind main is owned by the app: with Auto-rebase on, the PR's worktree is rebased on its
//! base's head and pushed with a lease; a conflict `git rerere` knows is replayed, else the PR moves to Conflicts with
//! main. Conflicts with main is owned by the conflict session (kind conflict, pr-conflict) when Solve conflicts is on:
//! its words `prw conflicts-solved` and `prw conflicts-call`. A rebase runs only in Behind main, after the owner before
//! it is done: staged fixes and a push come first. Each check trial-merges your open PRs into their base.
pub mod act;
mod attempt;
pub mod conflict;
mod github;
mod note;
pub mod now;
pub mod rebase;
mod retarget;
mod start;
pub mod trial;

use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pictures::open_keys;

/// The switch of each card (`auto_rebase`) and the one for the conflict session (`solve_conflicts`).
pub const REBASE_SWITCH: &str = "auto_rebase";
pub const SOLVE_SWITCH: &str = "solve_conflicts";

/// The open PR of the same repo whose branch is `picture`'s base: the one it is built on.
pub fn base_of(ctx: &Ctx, picture: &Picture) -> Result<Option<(String, Picture)>, Failure> {
    let (repo, _) = prw_push::split(&picture.key)?;
    let prefix = format!("{repo}#");
    for key in open_keys(ctx)? {
        if key == picture.key || !key.starts_with(&prefix) {
            continue;
        }
        let other = ctx.picture(&key)?;
        if !other.branch.is_empty() && other.branch == picture.base {
            return Ok(Some((key, other)));
        }
    }
    Ok(None)
}
