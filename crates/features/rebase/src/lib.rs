//! Behind main and conflicts. Behind main is owned by the app: with Auto-rebase on, the PR's worktree is rebased on its
//! base's head and pushed with a lease; a conflict `git rerere` knows is replayed, else the PR moves to Conflicts with
//! main. Conflicts with main is owned by the conflict session (kind conflict, pr-conflict) when Solve conflicts is on:
//! its words `prw conflicts-solved` and `prw conflicts-call`. A rebase runs only in Behind main, after the owner before
//! it is done: staged fixes and a push come first. Each check trial-merges your open PRs into their base.
//!
//! A rebase is left alone, never overwritten, when the branch has someone else's commits, your own checkout holds
//! unpushed or unsaved work, or the repo's check command fails (`guards`); it waits while gh is logged in as another
//! account, outside the working hours (Auto-rebase only) and for its turn (`turn`: one rebase at a time). What it did
//! last is kept for the card (`result`); a skip is tried again only once the PR's head or its base's moves. A push is
//! followed by one comment (`note`), the private review carried over when no patch changed (`carry`, `rangediff`,
//! `linemap`) and one line to the ticket's session (`told`).
mod act;
mod attempt;
mod carry;
pub mod conflict;
mod guards;
mod linemap;
mod note;
pub mod now;
mod pushed;
mod rangediff;
pub mod rebase;
pub mod result;
mod retarget;
mod start;
mod told;
mod trial;
mod turn;
mod unsaved;

use prw_core::check::Place;
use prw_core::prkey::PrKey;
use prw_core::table::Registry;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pictures::open_keys;

/// The switch of each card (`auto_rebase`) and the one for the conflict session (`solve_conflicts`).
pub const REBASE_SWITCH: &str = "auto_rebase";
pub const SOLVE_SWITCH: &str = "solve_conflicts";

/// Each check trial-merges the PRs it read before their cards are written, and Auto-rebase acts in its turn among the
/// switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Read, trial::run);
    registry.add_step(Place::Rebase, act::run);
}

/// The open PR of the same repo whose branch is `picture`'s base: the one it is built on.
pub fn base_of(ctx: &Ctx, picture: &Picture) -> Result<Option<(String, Picture)>, Failure> {
    let pr_key: PrKey = picture.key.parse()?;
    let repo = pr_key.repo();
    for key in open_keys(ctx)? {
        if key == picture.key || PrKey::repo_of(&key) != Some(repo) {
            continue;
        }
        let other = ctx.picture(&key)?;
        if !other.branch.is_empty() && other.branch == picture.base {
            return Ok(Some((key, other)));
        }
    }
    Ok(None)
}
