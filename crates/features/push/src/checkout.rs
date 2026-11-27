use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::gitcli::GitCli;
use prw_core::settings::Repo;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;

use crate::stopped::Stopped;
use crate::Error;

pub struct Checkout;

#[derive(Clone, Copy)]
pub enum Press {
    Keep,
    Throw,
}

impl Checkout {
    pub fn session_in(ctx: &Ctx, place: &Path) -> Option<Record> {
        let place = place.to_string_lossy();
        prw_sessions::record::Record::live(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .find(|session| session.folder == place)
    }

    pub fn ensure(
        ctx: &Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        picture: &Picture,
    ) -> Result<PathBuf, Error> {
        let git = GitCli::find()?;
        let place = Checkouts::new(state_dir).pr_worktree(pr);
        Stopped::at(&place, &git).give_up(ctx);
        let live = Self::session_in(ctx, &place).is_some();
        Checkouts::new(state_dir)
            .ensure(&git, repo, pr, &picture.branch, &picture.head, live)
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
        let git = GitCli::find().map_err(usage)?;
        match how {
            Press::Keep => {
                Checkouts::new(state_dir).keep(&git, &watched, pr, &picture.branch, &picture.head)
            }
            Press::Throw => Checkouts::new(state_dir).throw_away(
                &git,
                &watched,
                pr,
                &picture.branch,
                &picture.head,
            ),
        }
        .map_err(refused)
    }
}
