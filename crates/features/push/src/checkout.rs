use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_store::checkouts::Checkouts;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_types::failure::{refused, Failure};
use prw_types::settings::Repo;

use crate::stopped::Stopped;
use crate::Error;

pub struct Checkout<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) git: &'a dyn Git,
    pub(crate) branches: &'a dyn GitHost,
}

#[derive(Clone, Copy)]
pub enum Press {
    Keep,
    Throw,
}

impl<'a> Checkout<'a> {
    pub fn of(state_dir: &'a StateDir, git: &'a dyn Git, branches: &'a dyn GitHost) -> Self {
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

    fn map_checkout_err(why: prw_store::CheckoutsError) -> Error {
        match why {
            prw_store::CheckoutsError::Unsaved(_) => Error::Unsaved(why.to_string()),
            why @ (prw_store::CheckoutsError::OwnerWorking(_)
            | prw_store::CheckoutsError::NoCheckout(_)
            | prw_store::CheckoutsError::NothingToKeep(_)
            | prw_store::CheckoutsError::Clash(_)
            | prw_store::CheckoutsError::NotRemoved { .. }
            | prw_store::CheckoutsError::NotMade { .. }
            | prw_store::CheckoutsError::InTheWay(_)
            | prw_store::CheckoutsError::Lock(_)
            | prw_store::CheckoutsError::Git(_)) => Error::Checkouts(why),
        }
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
        self.checkouts()
            .ensure(repo, pr, &picture.branch, picture.head.as_ref(), live)
            .map_err(Self::map_checkout_err)
    }

    pub fn ensure_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        pr: &PrKey,
        picture: &Picture,
    ) -> Result<PathBuf, Error> {
        let key = pr.to_string();
        let stopped = lane
            .read(|ctx| {
                PullRequest::read(ctx, &key)
                    .ok()
                    .flatten()
                    .is_some_and(|one| one.is_stopped())
            })
            .map_err(Error::from)?;
        if stopped {
            return Err(Error::Refused("stopped by you".into()));
        }
        let place = self.state_dir.pr_worktree(pr);
        Stopped::at(&place, self.git).give_up_in(lane, &key);
        let live = lane
            .read(|ctx| Self::session_in(ctx, &place).is_some())
            .map_err(Error::from)?;
        self.checkouts()
            .ensure(repo, pr, &picture.branch, picture.head.as_ref(), live)
            .map_err(Self::map_checkout_err)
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
        let (branch, head) = (&picture.branch, picture.head.as_ref());
        match how {
            Press::Keep => checkouts.keep(&watched, pr, branch, head),
            Press::Throw => checkouts.throw_away(&watched, pr, branch, head, ctx.now),
        }
        .map_err(refused)
    }
}

#[cfg(test)]
#[path = "tests/checkout.rs"]
mod tests;
