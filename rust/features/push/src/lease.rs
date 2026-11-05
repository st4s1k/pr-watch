//! The one way PR Watch writes a branch: a push with a lease on the head its owner read. If someone pushed since, the
//! lease is lost and nothing is pushed.
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::keep;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PR};

/// How a push with a lease ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leased {
    Pushed,
    /// The branch is not at the head that was read: nothing was pushed.
    Lost,
}

/// Push the folder's HEAD to `branch` with a lease on `read`. A push that failed with the remote still at `read` is an
/// error (the network): the next check tries again.
pub fn push(git: &Git, folder: &Path, branch: &str, read: &str) -> Result<Leased, String> {
    let target = format!("HEAD:refs/heads/{branch}");
    let lease = format!("--force-with-lease=refs/heads/{branch}:{read}");
    match git.run(folder, &["push", "--quiet", &lease, "origin", &target]) {
        Ok(_) => Ok(Leased::Pushed),
        Err(why) => {
            let remote = format!("refs/heads/{branch}");
            let now = git
                .run(folder, &["ls-remote", "origin", &remote])
                .map_err(said)?;
            if now.split_whitespace().next() == Some(read) {
                Err(said(why))
            } else {
                Ok(Leased::Lost)
            }
        }
    }
}

/// The PR's head is what was just pushed: the kept picture says so until the next check reads GitHub. A rebase's push
/// (`level`) also leaves the PR level with its base, so a review that ends before then does not send it back to
/// Behind main.
pub fn moved(ctx: &mut Ctx, key: &str, head: &str, level: bool) -> Result<(), Failure> {
    let Some(facts) = keep::picture(ctx.conn, PR, key)? else {
        return Ok(());
    };
    let Ok(mut picture) = serde_json::from_str::<prw_pr::picture::Picture>(&facts) else {
        return Ok(());
    };
    picture.head = head.into();
    picture.behind_main &= !level;
    let at = keep::picture_at(ctx.conn, PR, key)?.unwrap_or(ctx.now);
    let kept = serde_json::to_string(&picture).unwrap_or(facts);
    keep::put_picture(ctx.conn, PR, key, at, &kept)
}
