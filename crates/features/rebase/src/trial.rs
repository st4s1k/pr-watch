use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::SystemTime;

use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_pr::picture::Picture;
use prw_pr::pictures::Pictures;
use prw_store::check::Round;
use prw_store::checkouts::Checkouts;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::approved::Approved;
use crate::rules::trial::{CloneChecks, TrialLookVerdict, TrialRule};
use crate::turn::Turn;
use crate::unsaved::Worktree;
use crate::Error;

struct Fetched {
    clone: PathBuf,
    default_branch: String,
    missing: Vec<CommitSha>,
}

impl Fetched {
    fn holds(&self, sha: &CommitSha) -> bool {
        !self.missing.contains(sha)
    }
}

struct Clones(HashMap<String, Result<Fetched, String>>);

struct Group {
    repo: Repo,
    refs: BTreeSet<String>,
    members: Vec<usize>,
}

impl Group {
    fn of(repo: &Repo) -> Group {
        Group {
            repo: repo.clone(),
            refs: BTreeSet::new(),
            members: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BaseFacts {
    tip: prw_types::CommitSha,
    behind_by: u32,
    forked: prw_types::CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Looked {
    behind: bool,
    conflicts: bool,
    base_facts: Option<BaseFacts>,
}

impl Looked {
    fn whole(&self) -> bool {
        !self.behind || self.base_facts.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Seen {
    clone: PathBuf,
    base: CommitSha,
    head: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Made {
    clone: PathBuf,
    born: SystemTime,
}

impl Made {
    fn of(clone: &Path) -> Option<Made> {
        let born = std::fs::metadata(clone.join(".git"))
            .and_then(|meta| meta.created())
            .ok()?;
        Some(Made {
            clone: clone.to_path_buf(),
            born,
        })
    }
}

#[derive(Clone, Debug)]
struct Held {
    default_branch: String,
    shas: HashSet<CommitSha>,
}

struct Kept<K, V> {
    kept: HashMap<K, V>,
    used: HashMap<K, V>,
}

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Kept {
            kept: HashMap::new(),
            used: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash, V> Kept<K, V> {
    fn known(&self, key: &K) -> Option<&V> {
        self.used.get(key).or_else(|| self.kept.get(key))
    }

    fn round_ended(&mut self) {
        self.kept = std::mem::take(&mut self.used);
    }
}

#[derive(Default)]
struct Answers {
    looks: Kept<Seen, Looked>,
    clones: Kept<Made, Held>,
}

impl Answers {
    fn shared() -> MutexGuard<'static, Answers> {
        static ANSWERS: OnceLock<Mutex<Answers>> = OnceLock::new();
        ANSWERS
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&mut self, seen: &Seen) -> Option<Looked> {
        let looked = self.looks.known(seen).cloned()?;
        self.looks.used.insert(seen.clone(), looked.clone());
        Some(looked)
    }

    fn keep(&mut self, seen: Seen, looked: &Looked) {
        if looked.whole() {
            self.looks.used.insert(seen, looked.clone());
        }
    }

    fn held(&self, made: &Made) -> Option<Held> {
        self.clones.known(made).cloned()
    }

    fn hold(&mut self, made: Made, held: Held) {
        match self.clones.used.entry(made) {
            Entry::Occupied(mut one) => one.get_mut().shas.extend(held.shas),
            Entry::Vacant(one) => {
                one.insert(held);
            }
        }
    }

    fn round_ended(&mut self) {
        self.looks.round_ended();
        self.clones.round_ended();
    }
}

pub struct Trial<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub branches: &'a dyn GitHost,
    pub main_shas: &'a HashMap<String, CommitSha>,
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
            main_shas: round.main_shas,
        };
        let settings = Settings::of(round.state_dir);
        let pictures = Pictures::found(round.found);
        let open = pictures
            .iter_mut()
            .filter(|one| one.mine && !one.your_draft() && !one.merged && !one.closed)
            .collect();
        trial.fill_all(&settings, open);
        let approved = Approved {
            trial: &trial,
            conn: round.conn,
        };
        for picture in pictures.iter() {
            if let Err(why) = approved.compare(&settings, picture) {
                log::action(&format!(
                    "{}: approval not compared: {}",
                    picture.key, why.line
                ));
            }
        }
    }

    pub(crate) fn owner_of(settings: &Settings, picture: &Picture) -> Option<(PrKey, Repo)> {
        #[cfg(test)]
        OWNER_CALLS.set(OWNER_CALLS.get() + 1);
        let pr = picture.key.parse::<PrKey>().ok()?;
        let repo = pr.repo_name().and_then(|name| settings.repo(&name))?;
        Some((pr, repo))
    }

    fn facts(&self, clone: PathBuf, repo: &Repo, pictures: &[&Picture]) -> Fetched {
        let made = Made::of(&clone);
        let held = made.as_ref().and_then(|made| Answers::shared().held(made));
        let default_branch = held.as_ref().map_or_else(
            || self.git.default_branch(&clone),
            |held| held.default_branch.clone(),
        );
        let heads = pictures
            .iter()
            .filter(|picture| picture.base == default_branch)
            .filter_map(|picture| picture.head.as_ref());
        let shas: Vec<CommitSha> = self
            .main_shas
            .get(repo.name.as_str())
            .into_iter()
            .chain(heads)
            .cloned()
            .collect();
        let asking: Vec<CommitSha> = shas
            .iter()
            .filter(|sha| !held.as_ref().is_some_and(|held| held.shas.contains(*sha)))
            .cloned()
            .collect();
        let answer = if asking.is_empty() {
            Ok(Vec::new())
        } else {
            self.git.missing(&clone, &asking)
        };
        let missing = match (answer, made) {
            (Ok(missing), Some(made)) => {
                let held = Held {
                    default_branch: default_branch.clone(),
                    shas: shas
                        .into_iter()
                        .filter(|sha| !missing.contains(sha))
                        .collect(),
                };
                Answers::shared().hold(made, held);
                missing
            }
            (Ok(missing), None) => missing,
            (Err(_), _) => asking,
        };
        Fetched {
            clone,
            default_branch,
            missing,
        }
    }

    fn clone_has_all(
        &self,
        checkouts: &Checkouts<'_>,
        repo: &Repo,
        pictures: &[&Picture],
    ) -> Option<Fetched> {
        let clone = checkouts.clone_dir(repo);
        let clone_exists = clone.join(".git").exists();
        let has_main_sha = self.main_shas.contains_key(repo.name.as_str());
        if !clone_exists || !has_main_sha {
            return None;
        }
        let facts = self.facts(clone, repo, pictures);
        let heads_known = pictures
            .iter()
            .filter(|picture| picture.base == facts.default_branch)
            .all(|picture| picture.head.is_some());
        TrialRule::clone_has_all(
            &CloneChecks {
                clone_exists,
                has_main_sha,
                all_missing_empty: facts.missing.is_empty(),
            },
            heads_known,
        )
        .then_some(facts)
    }

    fn fill_all(&self, settings: &Settings, pictures: Vec<&mut Picture>) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "cards",
            part = "trial_merge"
        )
        .entered();
        let owners: Vec<Option<(PrKey, Repo)>> = pictures
            .iter()
            .map(|picture| Self::owner_of(settings, picture))
            .collect();
        let mut wanted: BTreeMap<String, Group> = BTreeMap::new();
        for (at, (picture, owner)) in pictures.iter().zip(&owners).enumerate() {
            if let Some((_, repo)) = owner {
                let group = wanted
                    .entry(repo.name.as_str().to_string())
                    .or_insert_with(|| Group::of(repo));
                group.refs.insert(picture.base.clone());
                group.refs.insert(picture.branch.clone());
                group.members.push(at);
            }
        }
        let checkouts = Checkouts::new(self.state_dir, self.git, self.branches);
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let clones = std::thread::scope(|scope| {
            let jobs: Vec<_> = wanted
                .iter()
                .map(|(name, group)| {
                    let checkouts = &checkouts;
                    let dispatch = dispatch.clone();
                    let repo_pics: Vec<&Picture> =
                        group.members.iter().map(|at| &*pictures[*at]).collect();
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            if let Some(facts) =
                                self.clone_has_all(checkouts, &group.repo, &repo_pics)
                            {
                                return (name.clone(), Ok(facts));
                            }
                            let _part = tracing::info_span!(
                                target: "spans",
                                "check.part",
                                step = "cards",
                                part = "trial_fetch",
                                repo = name.as_str()
                            )
                            .entered();
                            let refs: Vec<&str> = group.refs.iter().map(String::as_str).collect();
                            let fetched = checkouts
                                .clone_fetch(&group.repo, &refs)
                                .map(|clone| self.facts(clone, &group.repo, &repo_pics))
                                .map_err(|why| why.to_string());
                            (name.clone(), fetched)
                        })
                    })
                })
                .collect();
            Clones(jobs.into_iter().filter_map(|job| job.join().ok()).collect())
        });
        for (picture, owner) in pictures.into_iter().zip(owners) {
            let Some((pr, repo)) = owner else {
                continue;
            };
            let name = repo.name.as_str();
            let shared = wanted
                .get(name)
                .is_some_and(|group| group.members.len() > 1);
            let failed = matches!(clones.0.get(name), Some(Err(_)));
            if shared && failed && checkouts.clone_dir(&repo).join(".git").exists() {
                let refs = [picture.base.as_str(), picture.branch.as_str()];
                let fetched = checkouts
                    .clone_fetch(&repo, &refs)
                    .map(|clone| self.facts(clone, &repo, &[&*picture]))
                    .map_err(|why| why.to_string());
                self.fill(picture, &pr, &repo, &fetched);
            } else {
                self.fill_from(picture, &pr, &repo, &clones);
            }
        }
        Answers::shared().round_ended();
    }

    fn fill_from(&self, picture: &mut Picture, pr: &PrKey, repo: &Repo, clones: &Clones) {
        match clones.0.get(repo.name.as_str()) {
            Some(fetched) => self.fill(picture, pr, repo, fetched),
            None => self.fill(picture, pr, repo, &Err(Error::NotFetched.to_string())),
        }
    }

    fn fill(
        &self,
        picture: &mut Picture,
        pr: &PrKey,
        repo: &Repo,
        fetched: &Result<Fetched, String>,
    ) {
        let looked = match fetched {
            Ok(facts) => self
                .look(facts, repo.name.as_str(), picture)
                .map_err(|why| why.to_string()),
            Err(why) => Err(why.clone()),
        };
        let verdict = match &looked {
            Ok(Some(looked)) => Ok(Some(TrialLookVerdict {
                behind: looked.behind,
                conflicts: looked.conflicts,
                tip: looked.base_facts.as_ref().map(|facts| facts.tip.clone()),
                behind_by: looked
                    .base_facts
                    .as_ref()
                    .map_or(0, |facts| facts.behind_by),
                forked: looked
                    .base_facts
                    .as_ref()
                    .map(|facts| facts.forked.clone()),
            })),
            Ok(None) => Ok(None),
            Err(why) => {
                log::action(&format!("{}: no trial merge: {why}", picture.key));
                Err(why.clone())
            }
        };
        let tree = Worktree {
            state_dir: self.state_dir,
            pr,
            git: self.git,
            branches: self.branches,
        };
        let stopped_at_rest = Turn::at_rest(self.state_dir, &picture.key, || {
            tree.stopped_at(picture.head_str())
        });
        TrialRule::fill_picture(picture, &verdict, stopped_at_rest);
    }

    fn look(
        &self,
        fetched: &Fetched,
        repo_name: &str,
        picture: &Picture,
    ) -> Result<Option<Looked>, Error> {
        if picture.base != fetched.default_branch {
            return Ok(None);
        }
        let clone = fetched.clone.as_path();
        let remote_ref = format!("refs/remotes/origin/{}", picture.base);
        let known = self
            .main_shas
            .get(repo_name)
            .filter(|sha| fetched.holds(sha));
        let base = known.map_or(remote_ref.as_str(), CommitSha::as_str);
        let Some(head) = picture.head.as_ref().filter(|head| fetched.holds(head)) else {
            return Err(Error::NotFetched);
        };
        let Some(known) = known else {
            return self.compare(clone, base, None, head).map(Some);
        };
        let seen = Seen {
            clone: clone.to_path_buf(),
            base: known.clone(),
            head: head.clone(),
        };
        if let Some(looked) = Answers::shared().known(&seen) {
            return Ok(Some(looked));
        }
        let looked = self.compare(clone, base, Some(known), head)?;
        Answers::shared().keep(seen, &looked);
        Ok(Some(looked))
    }

    fn compare(
        &self,
        clone: &Path,
        base: &str,
        known: Option<&CommitSha>,
        head: &CommitSha,
    ) -> Result<Looked, Error> {
        let lacks = self.git.count(clone, head.as_str(), base);
        let behind = !lacks.as_ref().is_ok_and(|lacks| *lacks == 0);
        let merges = self.git.merges(clone, base, head.as_str())?;
        let base_facts = if behind {
            self.base_facts(clone, base, known, head.as_str(), lacks.ok())
        } else {
            None
        };
        Ok(Looked {
            behind,
            conflicts: !merges,
            base_facts,
        })
    }

    fn base_facts(
        &self,
        clone: &Path,
        base: &str,
        known: Option<&CommitSha>,
        head: &str,
        lacks: Option<u32>,
    ) -> Option<BaseFacts> {
        let behind_by = lacks?;
        let tip = known.cloned().or_else(|| self.git.resolve(clone, base))?;
        let forked = self.git.merge_base(clone, base, head).ok()?;
        Some(BaseFacts {
            tip: tip.short(),
            behind_by,
            forked: forked.short(),
        })
    }
}

#[cfg(test)]
thread_local! {
    static OWNER_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn reset_owner_calls() {
    OWNER_CALLS.set(0);
}

#[cfg(test)]
fn owner_calls() -> usize {
    OWNER_CALLS.get()
}

#[cfg(test)]
#[path = "tests/trial.rs"]
mod tests;
