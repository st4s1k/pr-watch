//! `prw checkout <repo> <pr>`: the PR's worktree, at the head its picture says, made if it is not there. It prints the
//! folder: the one place the fix is made.
use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::checkouts;
use prw_core::git::Git;
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;

use crate::stopped::Stopped;
use crate::Error;

/// The PR's worktree: found, made, and kept or thrown away.
pub struct Checkout;

/// What a press on a checkout's unsaved changes does.
#[derive(Clone, Copy)]
pub enum Press {
    Keep,
    Throw,
}

impl Checkout {
    /// The live session that works in the PR's worktree, none while nobody does.
    pub fn session_in(ctx: &Ctx, place: &Path) -> Option<Record> {
        let place = place.to_string_lossy();
        prw_sessions::record::Record::live(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .find(|session| session.folder == place)
    }

    /// The PR's worktree at the head of its picture: `checkouts::ensure`, told whether a session lives in it. A rebase
    /// stopped there is given up first (`Stopped::give_up`), for every start that asks: it is never leftover files.
    pub fn ensure(
        ctx: &Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        picture: &Picture,
    ) -> Result<PathBuf, Error> {
        let git = Git::find()?;
        let place = Checkouts::new(state_dir).pr_worktree(pr);
        Stopped(&place).give_up(ctx);
        let live = Self::session_in(ctx, &place).is_some();
        checkouts::ensure(
            &git,
            state_dir,
            repo,
            pr,
            &picture.branch,
            &picture.head,
            live,
        )
        .map_err(|why| match why {
            prw_core::CheckoutsError::Unsaved(_) => Error::Unsaved(why.to_string()),
            why @ (prw_core::CheckoutsError::OwnerWorking(_)
            | prw_core::CheckoutsError::NoCheckout(_)
            | prw_core::CheckoutsError::Clash(_)
            | prw_core::CheckoutsError::NotRemoved { .. }
            | prw_core::CheckoutsError::NotMade { .. }
            | prw_core::CheckoutsError::Git(_)) => Error::Checkouts(why),
        })
    }

    pub fn run(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<PathBuf, Failure> {
        let (watched, picture) = Self::of(ctx, state_dir, pr)?;
        Self::ensure(ctx, state_dir, &watched, pr, &picture).map_err(|why| refused(why.to_string()))
    }

    /// The watched repo and the picture of a PR whose checkout is asked for.
    fn of(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<(Repo, Picture), Failure> {
        let (key, repo) = (pr.to_string(), pr.repo());
        let watched = Settings::of(state_dir)
            .repo(repo)
            .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
        let picture = ctx.picture(&key)?;
        if picture.branch.is_empty() {
            return Err(refused(format!(
                "{key} has no picture kept: no branch to check out"
            )));
        }
        Ok((watched, picture))
    }

    /// Keep or Throw away the unsaved changes of a PR's checkout that no session works in. A live session's checkout is
    /// its owner's: the press is refused.
    pub fn press(
        ctx: &Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        how: Press,
    ) -> Result<PathBuf, Failure> {
        let (watched, picture) = Self::of(ctx, state_dir, pr)?;
        if Self::session_in(ctx, &Checkouts::new(state_dir).pr_worktree(pr)).is_some() {
            return Err(refused(format!(
                "a session works in {}: its owner is working there",
                pr.shown()
            )));
        }
        let git = Git::find().map_err(usage)?;
        match how {
            Press::Keep => checkouts::keep(
                &git,
                state_dir,
                &watched,
                pr,
                &picture.branch,
                &picture.head,
            ),
            Press::Throw => checkouts::throw_away(
                &git,
                state_dir,
                &watched,
                pr,
                &picture.branch,
                &picture.head,
            ),
        }
        .map_err(refused)
    }
}
