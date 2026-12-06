use prw_core::branches::Branches;
use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::settings::Repo;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;

use crate::stopped::Stopped;
use crate::Error;

pub struct Checkout<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) git: &'a dyn Git,
    pub(crate) branches: &'a dyn Branches,
}

#[derive(Clone, Copy)]
pub enum Press {
    Keep,
    Throw,
}

impl<'a> Checkout<'a> {
    pub fn of(state_dir: &'a StateDir, git: &'a dyn Git, branches: &'a dyn Branches) -> Self {
        Checkout {
            state_dir,
            git,
            branches,
        }
    }

    fn checkouts(&self) -> Checkouts<'a> {
        Checkouts::new(self.state_dir, self.git, self.branches)
    }

    pub fn session_in(ctx: &Ctx, place: &Path) -> Option<Record> {
        let place = place.to_string_lossy();
        prw_sessions::record::Record::live(ctx.conn)
            .unwrap_or_default()
            .into_iter()
            .find(|session| session.folder == place)
    }

    pub fn ensure(
        &self,
        ctx: &Ctx,
        repo: &Repo,
        pr: &PrKey,
        picture: &Picture,
    ) -> Result<PathBuf, Error> {
        let key = pr.to_string();
        if PullRequest::read(ctx, &key)
            .ok()
            .flatten()
            .is_some_and(|one| one.is_stopped())
        {
            return Err(Error::Refused("stopped by you".into()));
        }
        let place = self.state_dir.pr_worktree(pr);
        Stopped::at(&place, self.git).give_up(ctx, &key);
        let live = Self::session_in(ctx, &place).is_some();
        let head = picture.head.parse().ok();
        self.checkouts()
            .ensure(repo, pr, &picture.branch, head.as_ref(), live)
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

    pub fn run(&self, ctx: &Ctx, pr: &PrKey) -> Result<PathBuf, Failure> {
        let (watched, picture) = self.watched(ctx, pr)?;
        self.ensure(ctx, &watched, pr, &picture)
            .map_err(|why| refused(why.to_string()))
    }

    fn watched(&self, ctx: &Ctx, pr: &PrKey) -> Result<(Repo, Picture), Failure> {
        let (key, repo) = (pr.to_string(), pr.repo());
        let watched = pr
            .repo_name()
            .and_then(|name| Settings::of(self.state_dir).repo(&name))
            .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
        let picture = ctx.picture(&key)?;
        if picture.branch.is_empty() {
            return Err(refused(format!(
                "{key} has no picture kept: no branch to check out"
            )));
        }
        Ok((watched, picture))
    }

    pub fn press(&self, ctx: &Ctx, pr: &PrKey, how: Press) -> Result<PathBuf, Failure> {
        let key = pr.to_string();
        if PullRequest::read(ctx, &key)
            .ok()
            .flatten()
            .is_some_and(|one| one.is_stopped())
        {
            return Err(refused("stopped by you"));
        }
        let (watched, picture) = self.watched(ctx, pr)?;
        if Self::session_in(ctx, &self.state_dir.pr_worktree(pr)).is_some() {
            return Err(refused(format!(
                "a session works in {}: its owner is working there",
                pr.shown()
            )));
        }
        let checkouts = self.checkouts();
        let (branch, head) = (&picture.branch, picture.head.parse().ok());
        match how {
            Press::Keep => checkouts.keep(&watched, pr, branch, head.as_ref()),
            Press::Throw => checkouts.throw_away(&watched, pr, branch, head.as_ref(), ctx.now),
        }
        .map_err(refused)
    }
}

#[cfg(test)]
#[path = "tests/checkout.rs"]
mod tests;
