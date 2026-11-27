use prw_core::git::Git;
use std::path::PathBuf;

use prw_core::checkouts::{Checkouts, REBASE_STOPPED};
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::checkout::Checkout;
use prw_push::stopped::Stopped;
use prw_push::yourcall::YourCall;
use prw_sessions::{owner::Owner, record::Record};

use crate::Error;

pub struct Worktree<'a> {
    pub state_dir: &'a StateDir,
    pub pr: &'a PrKey,
}

impl Worktree<'_> {
    pub(crate) fn folder(&self) -> PathBuf {
        self.state_dir.pr_worktree(self.pr)
    }

    fn stopped(&self) -> bool {
        GitCli::find().is_ok_and(|git| Stopped::at(&self.folder(), &git).is())
    }

    pub fn stopped_at(&self, head: &str) -> bool {
        let folder = self.folder();
        folder.exists()
            && GitCli::find().is_ok_and(|git| git.rebasing_from(&folder).as_deref() == Some(head))
    }

    fn owner_kind(&self, ctx: &Ctx) -> Option<Kind> {
        let pr = PullRequest::load(ctx, &self.pr.to_string()).ok()?;
        ctx.table().ok()?.state(pr.id())?.owner.session()
    }

    pub fn made_way(&self, ctx: &mut Ctx, holder: &str) -> Result<bool, Error> {
        let owner = self.owner_kind(ctx);
        let Some(held) = Record::get(ctx.conn, holder)?.filter(|one| {
            matches!(one.kind, Kind::Fix | Kind::Conflict | Kind::Check) && Some(one.kind) != owner
        }) else {
            return Ok(false);
        };
        let free = GitCli::find()
            .is_ok_and(|git| Stopped::at(&self.folder(), &git).holds_no_work_of_its_own());
        if !free {
            return Ok(false);
        }
        prw_sessions::end::End::of(self.state_dir).close(ctx.conn, &held)?;
        log::action(&format!(
            "{}: {holder} closed: the state's session takes the PR",
            self.pr
        ));
        Ok(true)
    }

    pub fn unblock(&self, ctx: &mut Ctx) -> Result<String, Error> {
        let Some(holder) = Checkout::session_in(ctx, &self.folder()) else {
            return Ok("nothing holds its folder".into());
        };
        if holder.kind == Kind::Mine {
            return Err(Error::Held(
                "your own session holds its folder: it stays".into(),
            ));
        }
        if self.made_way(ctx, &holder.id)? {
            return Ok(format!("closed {}", holder.id));
        }
        Ok(format!(
            "the {} session {} holds work of its own there: it stays",
            holder.kind.word(),
            holder.id
        ))
    }

    pub fn give_up_rebase(&self, ctx: &Ctx) -> String {
        let folder = self.folder();
        let git = GitCli::find().ok();
        let stopped = git.as_ref().map(|git| Stopped::at(&folder, git));
        let Some(stopped) = stopped.filter(Stopped::is) else {
            return "no rebase is stopped there".into();
        };
        stopped.give_up(ctx);
        if !stopped.is() {
            return "given up".into();
        }
        match Checkout::session_in(ctx, &folder) {
            Some(who) => format!(
                "kept: the {} session {} works there",
                who.kind.word(),
                who.id
            ),
            None => "kept: git did not end it".into(),
        }
    }

    pub fn who_is_on(&self, ctx: &Ctx) -> String {
        let key = self.pr.to_string();
        match Record::worker_of_pr(ctx.conn, &key).ok().flatten() {
            Some(one) if one.kind == Kind::Conflict => "its conflict session is on it".into(),
            Some(one) => format!("{} holds it", one.id),
            None => ctx
                .picture(&key)
                .ok()
                .and_then(|picture| {
                    Owner::of(&key, &picture.ticket, &picture.branch).held(ctx.conn, self.state_dir)
                })
                .unwrap_or_else(|| "no conflict session runs, Solve starts one".into()),
        }
    }

    pub fn blocks(&self, ctx: &Ctx, head: &str) -> bool {
        !self.stopped()
            && Checkout::session_in(ctx, &self.folder()).is_none()
            && self.has_leftovers(head)
    }

    fn has_leftovers(&self, head: &str) -> bool {
        let (Ok(git), Ok(github)) = (GitCli::find(), Github::find()) else {
            return false;
        };
        let checkouts = Checkouts::new(self.state_dir, &git, &github);
        !checkouts.leftovers(self.pr, head).is_empty()
    }

    pub fn ensure(&self, ctx: &mut Ctx, repo: &Repo, picture: &Picture) -> Result<PathBuf, Error> {
        let (git, github) = (GitCli::find()?, Github::find()?);
        let found = Checkout::of(self.state_dir, &git, &github)
            .ensure(ctx, repo, self.pr, picture)
            .map_err(Error::Push);
        if !Self::unsaved(&found) {
            return found;
        }
        let key = picture.key.as_str();
        if let Ok(kept) = PullRequest::load(ctx, key).map(PullRequest::into_kept) {
            let because = format!(
                "{REBASE_STOPPED}: {}. Keep or Throw away",
                found.as_ref().unwrap_err()
            );
            let _ = YourCall {
                key,
                job: &kept.job,
                word: Pr::YourCall.id(),
                because: &because,
                moves: true,
            }
            .send(ctx);
        }
        found
    }

    fn unsaved(found: &Result<PathBuf, Error>) -> bool {
        matches!(found, Err(Error::Push(prw_push::Error::Unsaved(_))))
    }
}
