use prw_core::git::{said, Files, Git};
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use std::path::PathBuf;

use prw_core::log::{self, OrLog};
use prw_core::session::Kind;
use prw_core::GitError;
use prw_pr::engine::Ctx;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::checkout::Checkout;
use prw_push::stopped::Stopped;
use prw_push::yourcall::YourCall;
use prw_sessions::lane::OfCtx;
use prw_sessions::{owner::Owner, record::Record};
use prw_store::checkouts::{Checkouts, Leftovers, LEFTOVERS_ACT, REBASE_STOPPED};
use prw_store::CheckoutsError;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::rules::conflict::ConflictRule;
use crate::rules::trial::TrialRule;
use crate::Error;

pub struct Worktree<'a> {
    pub state_dir: &'a StateDir,
    pub pr: &'a PrKey,
    pub git: &'a dyn Git,
    pub branches: &'a dyn GitHost,
}

impl Worktree<'_> {
    pub(crate) fn folder(&self) -> PathBuf {
        self.state_dir.pr_worktree(self.pr)
    }

    fn stopped(&self) -> bool {
        Stopped::at(&self.folder(), self.git).is()
    }

    pub fn stopped_at(&self, head: &str) -> bool {
        let folder = self.folder();
        let exists = folder.exists();
        let rebasing = exists.then(|| self.git.rebasing_from(&folder)).flatten();
        TrialRule::stopped_at(exists, rebasing.as_deref(), head)
    }

    fn owner_kind(&self, ctx: &Ctx) -> Option<Kind> {
        let pr = PullRequest::load(ctx, &self.pr.to_string()).ok()?;
        ctx.table().ok()?.state(pr.id())?.owner.session()
    }

    pub fn made_way(
        &self,
        ctx: &mut Ctx,
        holder: &prw_types::SessionId,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
    ) -> Result<bool, Error> {
        self.made_way_in(&DirectCtx::on(ctx), holder, sessions, programs)
    }

    pub fn made_way_in(
        &self,
        lane: &impl CtxLane,
        holder: &prw_types::SessionId,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
    ) -> Result<bool, Error> {
        let held = lane.read(|ctx| {
            let owner = self.owner_kind(ctx);
            Record::get(ctx.conn, holder).map(|found| {
                found.filter(|one| ConflictRule::can_make_way(Some(one.kind), owner, true))
            })
        })??;
        let Some(held) = held else {
            return Ok(false);
        };
        if !Stopped::at(&self.folder(), self.git).holds_no_work_of_its_own() {
            return Ok(false);
        }
        prw_sessions::end::End::of(self.state_dir, sessions, programs)
            .close_in(&OfCtx(lane), &held)?;
        log::action(&format!(
            "{}: {holder} closed: the state's session takes the PR",
            self.pr
        ));
        Ok(true)
    }

    pub fn unblock(
        &self,
        ctx: &mut Ctx,
        sessions: &dyn Sessions,
        programs: &dyn Programs,
    ) -> Result<String, Error> {
        let Some(holder) = Checkout::session_in(ctx, &self.folder())? else {
            return Ok("nothing holds its folder".into());
        };
        if holder.kind == Kind::Mine {
            return Err(Error::Held(
                "your own session holds its folder: it stays".into(),
            ));
        }
        if self.made_way(ctx, &holder.id, sessions, programs)? {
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
        let stopped = Stopped::at(&folder, self.git);
        if !stopped.is() {
            return "no rebase is stopped there".into();
        }
        let key = self.pr.to_string();
        stopped.give_up(ctx, &key);
        if !stopped.is() {
            return "given up".into();
        }
        match PullRequest::read(ctx, &key) {
            Ok(Some(one)) if one.is_stopped() => return "kept: stopped by you".into(),
            Err(why) => return format!("kept: {}", why.line),
            Ok(_) => {}
        }
        match Checkout::session_in(ctx, &folder) {
            Err(why) => format!("kept: {}", why.line),
            Ok(Some(who)) => format!(
                "kept: the {} session {} works there",
                who.kind.word(),
                who.id
            ),
            Ok(None) => "kept: git did not end it".into(),
        }
    }

    pub fn who_is_on(&self, ctx: &Ctx) -> String {
        match self.holder_words(ctx) {
            Ok(Some(held)) => held,
            Ok(None) => "no conflict session runs, Solve starts one".into(),
            Err(why) => why.line,
        }
    }

    fn holder_words(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        let key = self.pr.to_string();
        if let Some(one) = Record::worker_of_pr(ctx.conn, &key).map_err(Owner::unread)? {
            return Ok(Some(if one.kind == Kind::Conflict {
                "its conflict session is on it".into()
            } else {
                format!("{} holds it", one.id)
            }));
        }
        let Ok(picture) = ctx.picture(&key) else {
            return Ok(None);
        };
        Owner::of(
            &key,
            picture.ticket.as_ref(),
            &picture.branch,
            Some(self.git),
        )
        .held(ctx.conn, self.state_dir)
    }

    pub fn blocks(&self, ctx: &Ctx, head: &str) -> Result<bool, Failure> {
        Ok(TrialRule::has_leftovers_block(
            self.stopped(),
            Checkout::session_in(ctx, &self.folder())?.is_some(),
            self.has_leftovers(head),
        ))
    }

    fn has_leftovers(&self, head: &str) -> bool {
        let checkouts = Checkouts::new(self.state_dir, self.git, self.branches);
        !checkouts
            .leftovers(self.pr, head.parse().ok().as_ref(), Leftovers::AnyHead)
            .is_empty()
    }

    pub fn ensure(&self, ctx: &mut Ctx, repo: &Repo, picture: &Picture) -> Result<PathBuf, Error> {
        self.ensure_in(&DirectCtx::on(ctx), repo, picture)
    }

    pub fn ensure_in(
        &self,
        lane: &impl CtxLane,
        repo: &Repo,
        picture: &Picture,
    ) -> Result<PathBuf, Error> {
        let found = Checkout::of(self.state_dir, self.git, self.branches)
            .ensure_in(lane, repo, self.pr, picture)
            .and_then(|place| {
                let no_session = if picture.staged.fixes {
                    false
                } else {
                    lane.read(|ctx| Checkout::session_in(ctx, &place))??
                        .is_none()
                };
                if no_session {
                    let dirty = self.git.files(&place, Files::Changed).map_err(|why| {
                        prw_push::Error::Checkouts(GitError::Git(said(why)).into())
                    })?;
                    if !dirty.is_empty() {
                        return Err(prw_push::Error::Unsaved(
                            CheckoutsError::Unsaved(place).to_string(),
                        ));
                    }
                }
                Ok(place)
            })
            .map_err(Error::Push);
        let Err(err @ Error::Push(prw_push::Error::Unsaved(_))) = &found else {
            return found;
        };
        let key = picture.key.as_str();
        if let Ok(Ok(kept)) =
            lane.read(|ctx| PullRequest::load(ctx, key).map(PullRequest::into_kept))
        {
            let because = format!("{REBASE_STOPPED}: {err}. {LEFTOVERS_ACT}");
            YourCall {
                key,
                job: &kept.job,
                word: Pr::YourCall.id(),
                because: &because,
                moves: true,
            }
            .send_in(lane, self.git, self.branches)
            .or_log("your call");
        }
        found
    }
}

#[cfg(test)]
#[path = "tests/unsaved.rs"]
mod tests;
