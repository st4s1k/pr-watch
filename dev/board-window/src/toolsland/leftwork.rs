use super::run::LandRun as _;
use super::unkept::Unkept;
use super::world::Real;
use crate::queue::branch::Branch;
use crate::queue::text::free_name;
use crate::Error;
use std::fs;
use std::path::PathBuf;

const NAME: &str = "tools";

pub struct LeftWork<'a> {
    land: &'a Real,
    tree: PathBuf,
}

impl LeftWork<'_> {
    pub fn of(land: &Real) -> LeftWork<'_> {
        LeftWork {
            land,
            tree: land.tree(),
        }
    }

    pub fn keep(&self) -> Result<(), Unkept> {
        if !self.tree.is_dir() {
            return Ok(());
        }
        self.land.git(&self.tree, &["rebase", "--abort"]);
        self.save().map_err(|why| Unkept {
            why: why.to_string(),
            folder: self.set_aside().display().to_string(),
        })
    }

    fn save(&self) -> Result<(), Error> {
        if let Err(refused) = self.commit() {
            self.branch_off(&refused)?;
        }
        self.hold_tip()
    }

    fn branch_off(&self, refused: &Error) -> Result<(), Error> {
        let kept = self
            .land
            .ship
            .borrow()
            .q
            .branch
            .keep_work(&self.tree, NAME, "Parked")
            .map_err(|why| Error::Failed(format!("{why}; not on the item's branch: {refused}")))?;
        if let Some(branch) = kept {
            self.land.say(&format!(
                "  kept what the session left uncommitted: branch {branch} (not on the item's branch: {refused})"
            ));
        }
        Ok(())
    }

    fn hold_tip(&self) -> Result<(), Error> {
        let holders = self.land.git(
            &self.tree,
            &[
                "for-each-ref",
                "--count=1",
                "--contains",
                "HEAD",
                "refs/heads",
                "refs/remotes",
            ],
        );
        if !holders.ok() {
            return Err(holders.error("for-each-ref"));
        }
        if !holders.stdout.trim().is_empty() {
            return Ok(());
        }
        let branch = Branch::stopped_name(NAME);
        let made = self.land.git(&self.tree, &["branch", &branch, "HEAD"]);
        if !made.ok() {
            return Err(made.error("branch"));
        }
        self.land.say(&format!(
            "  kept what the session left on no branch: branch {branch}"
        ));
        Ok(())
    }

    fn commit(&self) -> Result<(), Error> {
        let status = self.land.git(&self.tree, &["status", "--porcelain"]);
        if !status.ok() {
            return Err(status.error("status"));
        }
        if status.stdout.is_empty() {
            return Ok(());
        }
        let added = self.land.git(&self.tree, &["add", "-A"]);
        if !added.ok() {
            return Err(added.error("add"));
        }
        let made = self.land.git(
            &self.tree,
            &[
                "commit",
                "-q",
                "-m",
                "Parked: what the session left uncommitted",
            ],
        );
        self.land.errors(&made.stderr);
        if made.ok() {
            Ok(())
        } else {
            Err(Error::Failed(made.refusal()))
        }
    }

    fn set_aside(&self) -> PathBuf {
        let repo = self.land.ship.borrow().q.branch.repo.clone();
        let from = self.tree.display().to_string();
        let to = free_name(&format!("{from}-kept"), &mut |path| {
            fs::symlink_metadata(path).is_ok()
        });
        if !self.land.logged(&repo, &["worktree", "move", &from, &to])
            && fs::rename(&from, &to).is_ok()
        {
            self.land.logged(&repo, &["worktree", "repair", &to]);
        }
        if self.tree.is_dir() {
            self.tree.clone()
        } else {
            PathBuf::from(to)
        }
    }
}
