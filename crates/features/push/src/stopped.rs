//! A rebase stopped in a PR's worktree. It is never leftover files: whoever asks for the PR's checkout (`checkout`)
//! has it given up first, unless a live session works there. The conflict session's and a session of yours' is left as
//! it is. PR Watch's own fix session keeps it only while a file of its own is staged or unsaved in the folder.
use std::path::Path;

use prw_core::git::{self, Git};
use prw_core::session::Kind;
use prw_pr::engine::Ctx;

use crate::checkout::Checkout;
use crate::Error;

/// What a rebase stopped in the PR's worktree `0` left there.
pub struct Stopped<'a>(pub &'a Path);

impl Stopped<'_> {
    /// The files in conflict now.
    pub fn unmerged(&self, git: &Git) -> Result<Vec<String>, Error> {
        self.files(git, &["diff", "--name-only", "--diff-filter=U"])
    }

    /// The files `args` makes git list in the worktree.
    fn files(&self, git: &Git, args: &[&str]) -> Result<Vec<String>, Error> {
        let listed = git
            .run(self.0, args)
            .map_err(|why| Error::Git(git::said(why)))?;
        Ok(listed.lines().map(String::from).collect())
    }

    /// True while a rebase is stopped in the worktree.
    pub fn is(&self) -> bool {
        self.0.exists() && Git::find().is_ok_and(|git| git.rebasing(self.0))
    }

    /// True when the worktree of a stopped rebase holds nothing but the rebase's own: each unsaved file is in clash
    /// (git lists such a file as changed too), and each staged file is in clash or a file of the commit the rebase
    /// replays. Any other file is a session's work. Unknown counts as no.
    pub fn holds_only_the_rebase(&self) -> bool {
        let Ok(git) = Git::find() else { return false };
        let replayed = [
            "diff-tree",
            "-r",
            "--name-only",
            "--no-commit-id",
            "REBASE_HEAD",
        ];
        let (Ok(clash), Ok(unsaved), Ok(staged), Ok(replayed)) = (
            self.unmerged(&git),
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

    /// True when a session of PR Watch has no work of its own in the worktree to lose: a stopped rebase holds only its
    /// own files (`holds_only_the_rebase`), and with none stopped no file is staged or unsaved. Unknown counts as no.
    pub fn holds_no_work_of_its_own(&self) -> bool {
        if self.is() {
            return self.holds_only_the_rebase();
        }
        let Ok(git) = Git::find() else { return false };
        let none = |args: &[&str]| self.files(&git, args).is_ok_and(|files| files.is_empty());
        none(&["diff", "--name-only"]) && none(&["diff", "--cached", "--name-only"])
    }

    /// The stopped rebase is given up, so its own files are gone and the worktree is as before it. The conflict
    /// session's and a session of yours' is left as it is. Under another session of PR Watch (its fix session) it is
    /// given up only while the worktree holds nothing but the rebase's own, so that session's staged or unsaved work
    /// is never lost.
    pub fn give_up(&self, ctx: &Ctx) {
        let Ok(git) = Git::find() else { return };
        if !self.is() {
            return;
        }
        let ours_to_give_up = match Checkout::session_in(ctx, self.0).map(|one| one.kind) {
            None => true,
            Some(Kind::Conflict | Kind::Mine) => false,
            Some(_) => self.holds_only_the_rebase(),
        };
        if ours_to_give_up {
            let _ = git.run(self.0, &["rebase", "--abort"]);
        }
    }
}
