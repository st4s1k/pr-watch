use std::path::Path;

use prw_core::branches::Branches;
use prw_core::check::Round;
use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;

use crate::rebase::{By, Rebase};
use crate::turn::Turn;
use crate::unsaved::Worktree;
use crate::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
struct BaseFacts {
    tip: String,
    behind_by: u32,
    forked: String,
}

pub struct Trial<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub branches: &'a dyn Branches,
}

impl Trial<'_> {
    pub fn run(round: &mut Round, git: Option<&dyn Git>, branches: Option<&dyn Branches>) {
        let (Some(git), Some(branches)) = (git, branches) else {
            return;
        };
        let trial = Trial {
            state_dir: round.state_dir,
            git,
            branches,
        };
        let settings = Settings::of(round.state_dir);
        for picture in Pictures::found(round.found)
            .iter_mut()
            .filter(|one| one.mine && !one.flags.draft && !one.merged && !one.closed)
        {
            trial.fill(&settings, picture);
        }
    }

    fn fill(&self, settings: &Settings, picture: &mut Picture) {
        let Ok(pr) = picture.key.parse::<PrKey>() else {
            return;
        };
        let Some(repo) = pr.repo_name().and_then(|name| settings.repo(&name)) else {
            return;
        };
        match self.look(&repo, picture) {
            Ok(Some((behind, conflicts, base_facts))) => {
                picture.main_diff.behind_main = behind;
                picture.main_diff.conflicts = conflicts;
                if let Some(facts) = base_facts.filter(|_| picture.tip.is_empty()) {
                    picture.tip = facts.tip;
                    picture.behind_by = facts.behind_by;
                    picture.forked = facts.forked;
                }
            }
            Ok(None) => {}
            Err(why) => log::action(&format!("{}: no trial merge: {why}", picture.key)),
        }
        let tree = Worktree {
            state_dir: self.state_dir,
            pr: &pr,
            git: self.git,
            branches: self.branches,
        };
        let turn = Turn::take(self.state_dir, By::Check).ok().flatten();
        if turn.is_some() && tree.stopped_at(&picture.head) {
            picture.main_diff.conflicts = true;
        }
    }

    fn look(
        &self,
        repo: &Repo,
        picture: &Picture,
    ) -> Result<Option<(bool, bool, Option<BaseFacts>)>, Error> {
        let clone = Checkouts::new(self.state_dir, self.git, self.branches)
            .clone_fetch(repo, &[&picture.base, &picture.branch])?;
        if picture.base != self.git.default_branch(&clone) {
            return Ok(None);
        }
        let base = format!("refs/remotes/origin/{}", picture.base);
        if !picture
            .head
            .parse()
            .is_ok_and(|sha| self.git.has_commit(&clone, &sha))
        {
            return Err(Error::NotFetched);
        }
        let behind = !self.git.is_ancestor(&clone, &base, &picture.head);
        let merges = self.git.merges(&clone, &base, &picture.head)?;
        let facts = if behind {
            self.base_facts(&clone, &base, &picture.head)
        } else {
            None
        };
        Ok(Some((behind, !merges, facts)))
    }

    fn base_facts(&self, clone: &Path, base: &str, head: &str) -> Option<BaseFacts> {
        let short = |sha: &str| Rebase::short(sha).to_string();
        let tip = self.git.resolve(clone, base)?;
        let lacks = self.git.count(clone, head, base).ok()?;
        let forked = self.git.merge_base(clone, base, head).ok()?;
        Some(BaseFacts {
            tip: short(tip.as_str()),
            behind_by: lacks,
            forked: short(forked.as_str()),
        })
    }
}

#[cfg(test)]
#[path = "tests/trial.rs"]
mod tests;
