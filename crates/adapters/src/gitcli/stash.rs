use std::path::Path;

use super::{parse_sha, GitCli};
use prw_core::filelock::FileLock;
use prw_core::git::{Aside, Failed, SetAside};
use prw_core::log::OrLog;
use prw_types::commitsha::CommitSha;

pub(super) struct GitStash<'a> {
    pub(super) git: &'a GitCli,
}

impl GitStash<'_> {
    fn stash_lock(&self, dir: &Path) -> Result<FileLock, Failed> {
        let common = self.git.run(dir, &["rev-parse", "--git-common-dir"])?;
        let common = Path::new(&common);
        let root = if common.is_absolute() {
            common.to_path_buf()
        } else {
            dir.join(common)
        };
        FileLock::wait(&root.join("pr-watch-stash.lock"))
            .map_err(|why| Failed::Said(why.to_string()))
    }

    fn stash_tip(&self, dir: &Path) -> Result<Option<CommitSha>, Failed> {
        let (code, out) = self.git.read(
            dir,
            &["rev-parse", "--verify", "--quiet", "refs/stash"],
            &[1],
        )?;
        if code == 1 {
            return Ok(None);
        }
        parse_sha(out.trim()).map(Some)
    }

    pub(super) fn set_aside(&self, dir: &Path, what: SetAside) -> Result<Option<Aside>, Failed> {
        let _lock = self.stash_lock(dir)?;
        let before = self.stash_tip(dir)?;
        match what {
            SetAside::All => {
                self.git
                    .done(dir, &["stash", "push", "--quiet", "--include-untracked"])?;
            }
            SetAside::Named(name) => self.git.done(
                dir,
                &[
                    "stash",
                    "push",
                    "--quiet",
                    "--include-untracked",
                    "-m",
                    &name,
                ],
            )?,
            SetAside::Tracked => self.git.done(dir, &["stash", "push", "--quiet"])?,
        }
        let after = self.stash_tip(dir)?;
        Ok(after
            .filter(|sha| before.as_ref() != Some(sha))
            .map(Aside::new))
    }

    pub(super) fn bring_back(
        &self,
        dir: &Path,
        aside: &Aside,
        with_index: bool,
    ) -> Result<(), Failed> {
        if with_index {
            self.git.done(
                dir,
                &["stash", "apply", "--quiet", "--index", aside.as_str()],
            )?;
        } else {
            self.git
                .done(dir, &["stash", "apply", "--quiet", aside.as_str()])?;
        }
        self.drop_stash(dir, aside).or_log("stash drop");
        Ok(())
    }

    pub(super) fn stashes(&self, dir: &Path) -> Result<Vec<(Aside, String)>, Failed> {
        Ok(self
            .git
            .lines(dir, &["stash", "list", "--format=%H\t%gs"])?
            .iter()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(sha, subject)| Some((Aside::new(sha.parse().ok()?), subject.to_string())))
            .collect())
    }

    pub(super) fn drop_stash(&self, dir: &Path, aside: &Aside) -> Result<(), Failed> {
        let _lock = self.stash_lock(dir)?;
        let slot = self
            .git
            .lines(dir, &["stash", "list", "--format=%gd\t%H"])?
            .into_iter()
            .find_map(|line| {
                let (name, sha) = line.split_once('\t')?;
                (sha == aside.as_str()).then(|| name.to_string())
            });
        if let Some(slot) = slot {
            self.git.done(dir, &["stash", "drop", "--quiet", &slot])?;
        }
        Ok(())
    }
}
