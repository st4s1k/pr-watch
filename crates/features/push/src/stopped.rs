use std::path::Path;

use prw_core::git::{self, Git};
use prw_core::session::Kind;
use prw_pr::engine::Ctx;

use crate::checkout::Checkout;
use crate::Error;

pub struct Stopped<'a>(pub &'a Path);

impl Stopped<'_> {
    pub fn unmerged(&self, git: &Git) -> Result<Vec<String>, Error> {
        self.files(git, &["diff", "--name-only", "--diff-filter=U"])
    }

    fn files(&self, git: &Git, args: &[&str]) -> Result<Vec<String>, Error> {
        let listed = git
            .run(self.0, args)
            .map_err(|why| Error::Git(git::said(why)))?;
        Ok(listed.lines().map(String::from).collect())
    }

    pub fn is(&self) -> bool {
        self.0.exists() && Git::find().is_ok_and(|git| git.rebasing(self.0))
    }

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

    pub fn holds_no_work_of_its_own(&self) -> bool {
        if self.is() {
            return self.holds_only_the_rebase();
        }
        let Ok(git) = Git::find() else { return false };
        let none = |args: &[&str]| self.files(&git, args).is_ok_and(|files| files.is_empty());
        none(&["diff", "--name-only"]) && none(&["diff", "--cached", "--name-only"])
    }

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
