//! The PR's checkout for a rebase or a conflict session. One that holds unsaved changes left from an earlier session
//! is not tried again at the same heads: the PR is Your call at once with the reason (the card's Keep or Throw away
//! moves the changes), and a PR in Your call is not rebased until its owner sends it on. A rebase stopped in the
//! checkout is not unsaved changes: it is given up and the rebase runs again, unless the conflict session or a session
//! of yours works there. PR Watch's own fix session in the folder keeps a stopped rebase only while a file of its own is
//! staged or unsaved there.
use std::path::{Path, PathBuf};

use prw_core::checkouts::{self, REBASE_STOPPED, UNSAVED};
use prw_core::git::{self, Git};
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::settings::Repo;
use prw_pr::done;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::{owner, record};

use crate::attempt;

/// `prw_push::checkout::ensure`; a refusal for unsaved changes also moves the PR to Your call, and the refusal is
/// still returned for the caller's one line in the actions log.
pub fn ensure(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, pr): (&Repo, &PrKey),
    picture: &Picture,
) -> Result<PathBuf, String> {
    (Worktree { state_dir, pr }).give_up_stopped(ctx);
    let found = prw_push::checkout::ensure(ctx, state_dir, repo, pr, picture);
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
    fn folder(&self) -> PathBuf {
        checkouts::worktree(self.state_dir, self.pr)
    }

    /// The files `args` makes git list in the worktree.
    fn files(&self, git: &Git, args: &[&str]) -> Result<Vec<String>, String> {
        let listed = git.run(&self.folder(), args).map_err(git::said)?;
        Ok(listed.lines().map(String::from).collect())
    }

    /// True while a rebase is stopped in the PR's worktree.
    fn stopped(&self) -> bool {
        let folder = self.folder();
        folder.exists() && Git::find().is_ok_and(|git| git.rebasing(&folder))
    }

    /// True while a rebase of the PR at `head` is stopped in its worktree. One that started from an older head says
    /// nothing of this one.
    pub fn stopped_at(&self, head: &str) -> bool {
        let folder = self.folder();
        folder.exists()
            && Git::find().is_ok_and(|git| git.rebasing_from(&folder).as_deref() == Some(head))
    }

    /// True when the worktree of a stopped rebase holds nothing but the rebase's own: each unsaved file is in clash
    /// (git lists such a file as changed too), and each staged file is in clash or a file of the commit the rebase
    /// replays. Any other file is a session's work. Unknown counts as no.
    pub fn holds_only_the_rebase(&self) -> bool {
        let folder = self.folder();
        let Ok(git) = Git::find() else { return false };
        let replayed = [
            "diff-tree",
            "-r",
            "--name-only",
            "--no-commit-id",
            "REBASE_HEAD",
        ];
        let (Ok(clash), Ok(unsaved), Ok(staged), Ok(replayed)) = (
            attempt::unmerged(&git, &folder),
            self.files(&git, &["diff", "--name-only"]),
            self.files(&git, &["diff", "--cached", "--name-only"]),
            self.files(&git, &replayed),
        ) else {
            return false;
        };
        unsaved.iter().all(|file| clash.contains(file))
            && staged
                .iter()
                .all(|file| clash.contains(file) || replayed.contains(file))
    }

    /// A rebase stopped in the PR's worktree is given up, so its own files are gone and the worktree is as before
    /// it. The conflict session's and a session of yours' is left as it is. Under another session of PR Watch (its
    /// fix session) it is given up only while the worktree holds nothing but the rebase's own, so that session's
    /// staged or unsaved work is never lost.
    fn give_up_stopped(&self, ctx: &Ctx) {
        let folder = self.folder();
        let Ok(git) = Git::find() else { return };
        if !self.stopped() {
            return;
        }
        let ours_to_give_up = match prw_push::checkout::session_in(ctx, &folder).map(|one| one.kind)
        {
            None => true,
            Some(Kind::Conflict | Kind::Mine) => false,
            Some(_) => self.holds_only_the_rebase(),
        };
        if ours_to_give_up {
            let _ = git.run(&folder, &["rebase", "--abort"]);
        }
    }

    /// PR Watch's own fix session that holds the PR is closed, so the conflict session takes it: the clash is the
    /// conflict session's. Its Claude conversation is kept and Auto-fix takes it up again. True when it was closed.
    /// Any other holder stays, and so does a fix session with a file of its own staged or unsaved in the folder.
    pub fn made_way(&self, ctx: &mut Ctx, holder: &str) -> Result<bool, String> {
        let Some(fix) = record::get(ctx.conn, holder)?.filter(|one| one.kind == Kind::Fix) else {
            return Ok(false);
        };
        if !self.holds_only_the_rebase() {
            return Ok(false);
        }
        prw_sessions::end::close(ctx.conn, self.state_dir, &fix)?;
        log::action(&format!(
            "{}: {holder} closed: the conflict session takes the PR",
            self.pr
        ));
        Ok(true)
    }

    /// Who is on the PR in Conflicts with main, for a press that is refused there: its conflict session, another
    /// session that holds it, your hold on it, or nobody, with what starts a conflict session.
    pub fn who_is_on(&self, ctx: &Ctx) -> String {
        let key = self.pr.to_string();
        match record::worker_of_pr(ctx.conn, &key).ok().flatten() {
            Some(one) if one.kind == Kind::Conflict => "its conflict session is on it".into(),
            Some(one) => format!("{} holds it", one.id),
            None => ctx
                .picture(&key)
                .ok()
                .and_then(|picture| {
                    let names = (key.as_str(), &*picture.ticket, &*picture.branch);
                    owner::held(ctx.conn, self.state_dir, names)
                })
                .unwrap_or_else(|| "no conflict session runs, Solve starts one".into()),
        }
    }

    /// True when real leftover files block the rebase of the PR at `head`: unsaved changes in its worktree, with no
    /// rebase stopped there and no live session working in it. `ensure` would refuse it.
    pub fn blocks(&self, ctx: &Ctx, head: &str) -> bool {
        !self.stopped()
            && prw_push::checkout::session_in(ctx, &self.folder()).is_none()
            && Git::find().is_ok_and(|git| {
                !checkouts::leftovers(&git, self.state_dir, self.pr, head).is_empty()
            })
    }
}
