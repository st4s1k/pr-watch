//! The PR's checkout for a rebase or a conflict session. One that holds unsaved changes left from an earlier session
//! is not tried again at the same heads: the PR is Your call at once with the reason (the card's Keep or Throw away
//! moves the changes), and a PR in Your call is not rebased until its owner sends it on. A rebase stopped in the
//! checkout is not unsaved changes: it is given up and the rebase runs again.
use std::path::{Path, PathBuf};

use prw_core::checkouts::{self, REBASE_STOPPED, UNSAVED};
use prw_core::git::Git;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_pr::done;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;

/// `prw_push::checkout::ensure`; a refusal for unsaved changes also moves the PR to Your call, and the refusal is
/// still returned for the caller's one line in the actions log.
pub fn ensure(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, pr): (&Repo, &PrKey),
    picture: &Picture,
) -> Result<PathBuf, String> {
    let mut found = prw_push::checkout::ensure(ctx, state_dir, repo, pr, picture);
    if unsaved(&found) && (Worktree { state_dir, pr }).gave_up_stopped() {
        found = prw_push::checkout::ensure(ctx, state_dir, repo, pr, picture);
    }
    if !unsaved(&found) {
        return found;
    }
    let key = picture.key.as_str();
    if let Ok(kept) = PullRequest::load(ctx, key).map(PullRequest::into_kept) {
        let because = format!(
            "{REBASE_STOPPED}: {}. Keep or Throw away",
            found.as_ref().unwrap_err()
        );
        let _ = done::apply_because(ctx, key, Pr::YourCall.id(), &kept.job, Some(&because));
    }
    found
}

/// True when the checkout was refused for unsaved changes, which is only said of one no live session works in.
fn unsaved(found: &Result<PathBuf, String>) -> bool {
    found.as_ref().is_err_and(|why| why.starts_with(UNSAVED))
}

/// The PR's worktree, as a rebase finds it.
pub struct Worktree<'a> {
    pub state_dir: &'a Path,
    pub pr: &'a PrKey,
}

impl Worktree<'_> {
    /// A rebase stopped in the PR's worktree is given up, so its own files are gone and the worktree is as before
    /// it. True when one was.
    fn gave_up_stopped(&self) -> bool {
        let folder = checkouts::worktree(self.state_dir, self.pr);
        Git::find().is_ok_and(|git| {
            git.rebasing(&folder) && git.run(&folder, &["rebase", "--abort"]).is_ok()
        })
    }

    /// True when real leftover files block the rebase of the PR at `head`: unsaved changes in its worktree, with no
    /// rebase stopped there and no live session working in it. `ensure` would refuse it.
    pub fn blocks(&self, ctx: &Ctx, head: &str) -> bool {
        let folder = checkouts::worktree(self.state_dir, self.pr);
        Git::find().is_ok_and(|git| {
            !git.rebasing(&folder)
                && !prw_push::checkout::session_in(ctx, &folder)
                && !checkouts::leftovers(&git, self.state_dir, self.pr, head).is_empty()
        })
    }
}
