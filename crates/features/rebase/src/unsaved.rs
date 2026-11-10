//! The PR's checkout for a rebase or a conflict session. One that holds unsaved changes left from an earlier session
//! is not tried again at the same heads: the PR is Your call at once with the reason (the card's Keep or Throw away
//! moves the changes), and a PR in Your call is not rebased until its owner sends it on.
use std::path::{Path, PathBuf};

use prw_core::checkouts::{REBASE_STOPPED, UNSAVED};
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
    let refusal = match prw_push::checkout::ensure(ctx, state_dir, repo, pr, picture) {
        Err(why) if why.starts_with(UNSAVED) => why,
        found => return found,
    };
    let key = picture.key.as_str();
    if let Ok(kept) = PullRequest::load(ctx, key).map(PullRequest::into_kept) {
        let because = format!("{REBASE_STOPPED}: {refusal}. Keep or Throw away");
        let _ = done::apply_because(ctx, key, Pr::YourCall.id(), &kept.job, Some(&because));
    }
    Err(refusal)
}
