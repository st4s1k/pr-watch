//! The PR's checkout for a rebase or a conflict session. One that holds unsaved changes left from an earlier session
//! is not tried again at the same heads: the PR is Your call at once with the reason (the card's Keep or Throw away
//! moves the changes), and a PR in Your call is not rebased until its owner sends it on. A rebase stopped in the
//! checkout is not unsaved changes: the checkout gives it up (`prw_push::stopped`) and the rebase runs again.
use std::path::PathBuf;

use prw_core::checkouts::{Checkouts, REBASE_STOPPED};
use prw_core::git::Git;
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

/// The PR's worktree, as a rebase finds it.
pub struct Worktree<'a> {
    pub state_dir: &'a StateDir,
    pub pr: &'a PrKey,
}

impl Worktree<'_> {
    pub(crate) fn folder(&self) -> PathBuf {
        Checkouts::new(self.state_dir).pr_worktree(self.pr)
    }

    /// True while a rebase is stopped in the PR's worktree.
    fn stopped(&self) -> bool {
        Stopped(&self.folder()).is()
    }

    /// True while a rebase of the PR at `head` is stopped in its worktree. One that started from an older head says
    /// nothing of this one.
    pub fn stopped_at(&self, head: &str) -> bool {
        let folder = self.folder();
        folder.exists()
            && Git::find().is_ok_and(|git| git.rebasing_from(&folder).as_deref() == Some(head))
    }

    /// The kind of session that owns the PR's kept state: its job, so it is no one's to close.
    fn owner_kind(&self, ctx: &Ctx) -> Option<Kind> {
        let pr = PullRequest::load(ctx, &self.pr.to_string()).ok()?;
        ctx.table().ok()?.state(pr.id())?.owner.session()
    }

    /// PR Watch's own fix, conflict or check session that holds the PR is closed when the state's job is not its own,
    /// so the session the state waits for takes the PR: in Conflicts with main a fix session goes and the conflict
    /// session takes it. Its Claude conversation is kept and Auto-fix takes it up again. True when it was closed. Any
    /// other holder stays, and so does a session with a file of its own staged or unsaved in the folder (with or
    /// without a stopped rebase).
    pub fn made_way(&self, ctx: &mut Ctx, holder: &str) -> Result<bool, Error> {
        let owner = self.owner_kind(ctx);
        let Some(held) = Record::get(ctx.conn, holder)?.filter(|one| {
            matches!(one.kind, Kind::Fix | Kind::Conflict | Kind::Check) && Some(one.kind) != owner
        }) else {
            return Ok(false);
        };
        if !Stopped(&self.folder()).holds_no_work_of_its_own() {
            return Ok(false);
        }
        prw_sessions::end::End::of(self.state_dir).close(ctx.conn, &held)?;
        log::action(&format!(
            "{}: {holder} closed: the state's session takes the PR",
            self.pr
        ));
        Ok(true)
    }

    /// `prw watch unblock`: the session that holds the PR's folder is closed when its job is not the PR's state. Your
    /// own session stays (an error). The line says what happened.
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

    /// `prw watch give-up-rebase`: the rebase stopped in the PR's folder is given up, unless a session works there
    /// (`Stopped::give_up`). The line says what happened.
    pub fn give_up_rebase(&self, ctx: &Ctx) -> String {
        let folder = self.folder();
        let stopped = Stopped(&folder);
        if !stopped.is() {
            return "no rebase is stopped there".into();
        }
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

    /// Who is on the PR in Conflicts with main, for a press that is refused there: its conflict session, another
    /// session that holds it, your hold on it, or nobody, with what starts a conflict session.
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

    /// True when real leftover files block the rebase of the PR at `head`: unsaved changes in its worktree, with no
    /// rebase stopped there and no live session working in it. `ensure` would refuse it.
    pub fn blocks(&self, ctx: &Ctx, head: &str) -> bool {
        !self.stopped()
            && Checkout::session_in(ctx, &self.folder()).is_none()
            && Git::find().is_ok_and(|git| {
                !Checkouts::new(self.state_dir)
                    .leftovers(&git, self.pr, head)
                    .is_empty()
            })
    }

    /// `Checkout::ensure` (prw_push); a refusal for unsaved changes also moves the PR to Your call, and the refusal is
    /// still returned for the caller's one line in the actions log.
    pub fn ensure(&self, ctx: &mut Ctx, repo: &Repo, picture: &Picture) -> Result<PathBuf, Error> {
        let found =
            Checkout::ensure(ctx, self.state_dir, repo, self.pr, picture).map_err(Error::Push);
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

    /// True when the checkout was refused for unsaved changes, which is only said of one no live session works in.
    fn unsaved(found: &Result<PathBuf, Error>) -> bool {
        matches!(found, Err(Error::Push(prw_push::Error::Unsaved(_))))
    }
}
