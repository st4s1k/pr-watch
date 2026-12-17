use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_store::check::Round;
use prw_store::checkouts::Checkouts;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::rebase::By;
use crate::turn::Turn;
use crate::unsaved::Worktree;
use crate::Error;

struct Clones(HashMap<String, Result<PathBuf, String>>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct BaseFacts {
    tip: prw_types::CommitSha,
    behind_by: u32,
    forked: prw_types::CommitSha,
}

pub struct Trial<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub branches: &'a dyn GitHost,
}

impl Trial<'_> {
    pub fn run(round: &mut Round, git: Option<&dyn Git>, branches: Option<&dyn GitHost>) {
        let (Some(git), Some(branches)) = (git, branches) else {
            return;
        };
        let trial = Trial {
            state_dir: round.state_dir,
            git,
            branches,
        };
        let settings = Settings::of(round.state_dir);
        let pictures = Pictures::found(round.found);
        let open = pictures
            .iter_mut()
            .filter(|one| one.mine && !one.your_draft() && !one.merged && !one.closed)
            .collect();
        trial.fill_all(&settings, open);
    }

    fn owner_of(settings: &Settings, picture: &Picture) -> Option<(PrKey, Repo)> {
        let pr = picture.key.parse::<PrKey>().ok()?;
        let repo = pr.repo_name().and_then(|name| settings.repo(&name))?;
        Some((pr, repo))
    }

    fn fill_all(&self, settings: &Settings, pictures: Vec<&mut Picture>) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "cards",
            part = "trial_merge"
        )
        .entered();
        let mut wanted: BTreeMap<String, (Repo, BTreeSet<String>)> = BTreeMap::new();
        for picture in &pictures {
            if let Some((_, repo)) = Self::owner_of(settings, picture) {
                let refs = &mut wanted
                    .entry(repo.name.as_str().to_string())
                    .or_insert_with(|| (repo, BTreeSet::new()))
                    .1;
                refs.insert(picture.base.clone());
                refs.insert(picture.branch.clone());
            }
        }
        let checkouts = Checkouts::new(self.state_dir, self.git, self.branches);
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let clones = std::thread::scope(|scope| {
            let jobs: Vec<_> = wanted
                .iter()
                .map(|(name, (repo, refs))| {
                    let checkouts = &checkouts;
                    let dispatch = dispatch.clone();
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            let _part = tracing::info_span!(
                                target: "spans",
                                "check.part",
                                step = "cards",
                                part = "trial_fetch",
                                repo = name.as_str()
                            )
                            .entered();
                            let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
                            let fetched = checkouts
                                .clone_fetch(repo, &refs)
                                .map_err(|why| why.to_string());
                            (name.clone(), fetched)
                        })
                    })
                })
                .collect();
            Clones(jobs.into_iter().filter_map(|job| job.join().ok()).collect())
        });
        let shared: HashMap<String, usize> = pictures
            .iter()
            .filter_map(|one| Self::owner_of(settings, one))
            .fold(HashMap::new(), |mut sums, (_, repo)| {
                *sums.entry(repo.name.as_str().to_string()).or_default() += 1;
                sums
            });
        for picture in pictures {
            let alone = Self::owner_of(settings, picture)
                .filter(|(_, repo)| shared.get(repo.name.as_str()).is_some_and(|n| *n > 1))
                .filter(|(_, repo)| matches!(clones.0.get(repo.name.as_str()), Some(Err(_))))
                .map(|(_, repo)| {
                    let refs = [picture.base.as_str(), picture.branch.as_str()];
                    checkouts
                        .clone_fetch(&repo, &refs)
                        .map_err(|why| why.to_string())
                });
            match alone {
                Some(fetched) => self.fill(settings, picture, &fetched),
                None => self.fill_from(settings, picture, &clones),
            }
        }
    }

    fn fill_from(&self, settings: &Settings, picture: &mut Picture, clones: &Clones) {
        let Some((_, repo)) = Self::owner_of(settings, picture) else {
            return;
        };
        match clones.0.get(repo.name.as_str()) {
            Some(fetched) => self.fill(settings, picture, fetched),
            None => self.fill(settings, picture, &Err(Error::NotFetched.to_string())),
        }
    }

    fn fill(&self, settings: &Settings, picture: &mut Picture, fetched: &Result<PathBuf, String>) {
        let Some((pr, _)) = Self::owner_of(settings, picture) else {
            return;
        };
        let looked = match fetched {
            Ok(clone) => self.look(clone, picture).map_err(|why| why.to_string()),
            Err(why) => Err(why.clone()),
        };
        match looked {
            Ok(Some((behind, conflicts, base_facts))) => {
                picture.main_diff.behind_main = behind;
                picture.main_diff.conflicts = conflicts;
                if let Some(facts) = base_facts.filter(|_| picture.tip.is_none()) {
                    picture.tip = Some(facts.tip);
                    picture.behind_by = facts.behind_by;
                    picture.forked = Some(facts.forked);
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
        if turn.is_some() && tree.stopped_at(picture.head_str()) {
            picture.main_diff.conflicts = true;
        }
    }

    fn look(
        &self,
        clone: &Path,
        picture: &Picture,
    ) -> Result<Option<(bool, bool, Option<BaseFacts>)>, Error> {
        if picture.base != self.git.default_branch(clone) {
            return Ok(None);
        }
        let base = format!("refs/remotes/origin/{}", picture.base);
        let Some(head) = &picture.head else {
            return Err(Error::NotFetched);
        };
        if !self.git.has_commit(clone, head) {
            return Err(Error::NotFetched);
        }
        let behind = !self.git.is_ancestor(clone, &base, head.as_str());
        let merges = self.git.merges(clone, &base, head.as_str())?;
        let facts = if behind {
            self.base_facts(clone, &base, head.as_str())
        } else {
            None
        };
        Ok(Some((behind, !merges, facts)))
    }

    fn base_facts(&self, clone: &Path, base: &str, head: &str) -> Option<BaseFacts> {
        let tip = self.git.resolve(clone, base)?;
        let lacks = self.git.count(clone, head, base).ok()?;
        let forked = self.git.merge_base(clone, base, head).ok()?;
        Some(BaseFacts {
            tip: tip.short(),
            behind_by: lacks,
            forked: forked.short(),
        })
    }
}

#[cfg(test)]
#[path = "tests/trial.rs"]
mod tests;
