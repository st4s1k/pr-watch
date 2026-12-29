use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::keep;
use crate::ondemand::OnDemand;
use crate::repoturn::RepoTurn;
use crate::stamps::Stamps;
use crate::store::{AsRx, Db};
use crate::CheckoutsError;
use prw_core::filelock::FileLock;
use prw_core::git::{not_removed, said, Aside, Failed, Files, Git, OnlyHere, SetAside};
use prw_core::githost::GitHost;
use prw_core::log::OrLog;
use prw_core::reach::Reach;
use prw_core::GitError;
use prw_types::clock;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::reponame::RepoName;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

const PUSHED: &str = "pushed";
const HALF: &str = "#new-";

pub(crate) fn repo_said(repo: &str, why: Failed) -> CheckoutsError {
    GitError::Git(format!("{repo}: {}", said(why))).into()
}

pub fn require_clean(git: &dyn Git, place: &Path, live: bool) -> Result<(), CheckoutsError> {
    let dirty = git
        .files(place, Files::Changed)
        .map_err(|why| GitError::Git(said(why)))?;
    if !dirty.is_empty() {
        return Err(if live {
            CheckoutsError::OwnerWorking(place.to_path_buf())
        } else {
            CheckoutsError::Unsaved(place.to_path_buf())
        });
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Leftovers {
    OffHead,
    AnyHead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketCheckout {
    Removed,
    InUse,
    Holds(OnlyHere),
}

#[derive(Clone, Copy)]
pub struct Checkouts<'a> {
    pub(crate) state: &'a StateDir,
    pub(crate) git: &'a dyn Git,
    branches: &'a dyn GitHost,
}

impl<'a> Checkouts<'a> {
    pub fn new(state: &'a StateDir, git: &'a dyn Git, branches: &'a dyn GitHost) -> Self {
        Self {
            state,
            git,
            branches,
        }
    }

    pub fn clone_dir(&self, repo: &Repo) -> PathBuf {
        self.state
            .checkouts()
            .join(".repos")
            .join(repo.name.as_str())
    }

    pub fn clone_fetch(&self, repo: &Repo, branches: &[&str]) -> Result<PathBuf, CheckoutsError> {
        self.fetched(repo, &Self::branch_specs(branches), false)
    }

    pub fn clone_fetch_pr(&self, repo: &Repo, number: PrNumber) -> Result<PathBuf, CheckoutsError> {
        self.fetched(repo, &[Self::pr_spec(number)], false)
    }

    pub fn clone_read(&self, repo: &Repo, branches: &[&str]) -> Result<PathBuf, CheckoutsError> {
        self.clone_read_specs(repo, &Self::branch_specs(branches))
    }

    pub fn clone_read_pr(&self, repo: &Repo, number: PrNumber) -> Result<PathBuf, CheckoutsError> {
        self.clone_read_specs(repo, &[Self::pr_spec(number)])
    }

    pub fn clone_read_default(&self, repo: &Repo) -> Result<(PathBuf, String), CheckoutsError> {
        let clone = self.clone_dir(repo);
        let made = !clone.join(".git").exists();
        if made {
            self.fetched(repo, &[], false)
                .map_err(|why| self.unreadable(repo, &why))?;
        }
        OnDemand::read(&clone);
        let branch = self.git.default_branch(&clone);
        let spec = Self::branch_specs(&[&branch]);
        if made {
            Stamps::of(&clone).touch(Stamps::dest(&spec[0]), SystemTime::now());
        }
        self.clone_read_specs(repo, &spec)?;
        Ok((clone, branch))
    }

    fn unreadable(&self, repo: &Repo, why: &CheckoutsError) -> CheckoutsError {
        match self.branches.unreadable(repo.host_or_default(), &repo.repo) {
            Some(unread) if unread.reach == Reach::Answered => GitError::Git(format!(
                "{}: not found, or your token cannot read it",
                repo.repo
            ))
            .into(),
            _ => GitError::Git(
                why.to_string()
                    .replacen(repo.name.as_str(), repo.repo.as_str(), 1),
            )
            .into(),
        }
    }

    pub fn pushed(&self, repo: &Repo) {
        let clone = self.clone_dir(repo);
        Stamps::of(&clone).touch(PUSHED, SystemTime::now());
    }

    fn branch_specs(branches: &[&str]) -> Vec<String> {
        branches
            .iter()
            .map(|branch| format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"))
            .collect()
    }

    fn pr_spec(number: PrNumber) -> String {
        format!("+refs/pull/{number}/head:refs/remotes/pr/{number}")
    }

    fn clone_read_specs(
        &self,
        repo: &Repo,
        tracking: &[String],
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_dir(repo);
        if self.fresh(&clone, tracking) {
            return Ok(clone);
        }
        self.fetched(repo, tracking, true)
    }

    fn fresh(&self, clone: &Path, tracking: &[String]) -> bool {
        let stamps = Stamps::of(clone);
        !stamps.younger(PUSHED)
            && !tracking.is_empty()
            && tracking.iter().all(|spec| {
                let to = Stamps::dest(spec);
                stamps.younger(to) && self.git.resolve(clone, to).is_some()
            })
    }

    fn fetched(
        &self,
        repo: &Repo,
        tracking: &[String],
        reading: bool,
    ) -> Result<PathBuf, CheckoutsError> {
        self.turn(repo)?.fetched(tracking, reading)
    }

    pub fn turn(&self, repo: &Repo) -> Result<RepoTurn<'a>, CheckoutsError> {
        Ok(RepoTurn::new(
            *self,
            repo.clone(),
            Self::alone(self.state, &repo.name)?,
        ))
    }

    pub(crate) fn fetched_alone(
        &self,
        repo: &Repo,
        tracking: &[String],
        reading: bool,
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_dir(repo);
        let broken = |why| repo_said(repo.name.as_str(), why);
        if reading && self.fresh(&clone, tracking) {
            return Ok(clone);
        }
        Self::sweep_half_made(repo, &clone);
        let made = !clone.join(".git").exists();
        if made {
            self.made_whole(repo, &clone)?;
        }
        let started = SystemTime::now();
        let mut fetch = self.git.fetch(&clone, tracking);
        if fetch.is_err() && !made && self.git.expanded_url(&clone).is_none() {
            self.made_whole(repo, &clone)?;
            fetch = self.git.fetch(&clone, tracking);
        }
        fetch.map_err(broken)?;
        let stamps = Stamps::of(&clone);
        for spec in tracking {
            stamps.touch(Stamps::dest(spec), started);
        }
        Ok(clone)
    }

    fn half_made(clone: &Path, repo: &Repo) -> PathBuf {
        clone.with_file_name(format!("{}{HALF}{}", repo.name, std::process::id()))
    }

    fn remove_dir_if_present(path: &Path) {
        if let Err(why) = fs::remove_dir_all(path) {
            if why.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(path = %path.display(), %why, "could not remove checkout directory");
            }
        }
    }

    fn sweep_half_made(repo: &Repo, clone: &Path) {
        let Some(Ok(entries)) = clone.parent().map(fs::read_dir) else {
            return;
        };
        let prefix = format!("{}{HALF}", repo.name);
        for entry in entries.filter_map(Result::ok) {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                Self::remove_dir_if_present(&entry.path());
            }
        }
    }

    fn made_whole(&self, repo: &Repo, clone: &Path) -> Result<(), CheckoutsError> {
        let half = Self::half_made(clone, repo);
        Self::remove_dir_if_present(&half);
        let target = half.to_string_lossy().into_owned();
        let moved = self
            .branches
            .clone_repo(repo, &target)
            .map_err(|why| repo_said(repo.name.as_str(), why))
            .and_then(|()| {
                Self::remove_dir_if_present(clone);
                fs::rename(&half, clone).map_err(|why| CheckoutsError::NotMade {
                    folder: clone.to_path_buf(),
                    why,
                })
            });
        if moved.is_err() {
            Self::remove_dir_if_present(&half);
        }
        moved
    }

    fn holds_file(folder: &Path) -> bool {
        let Ok(entries) = fs::read_dir(folder) else {
            return true;
        };
        entries.into_iter().any(|entry| match entry {
            Ok(entry) => match entry.file_type() {
                Ok(kind) if kind.is_dir() => Self::holds_file(&entry.path()),
                _ => true,
            },
            Err(_) => true,
        })
    }

    pub(crate) fn worktree_added(
        &self,
        repo: &Repo,
        clone: &Path,
        place: &Path,
        target: &str,
    ) -> Result<(), CheckoutsError> {
        if place.exists() {
            if Self::holds_file(place) {
                return Err(CheckoutsError::InTheWay(place.to_path_buf()));
            }
            Self::empty_dropped(place)?;
        }
        self.git.prune_worktrees(clone);
        self.git
            .add_worktree(clone, place, target)
            .map_err(|why| repo_said(repo.name.as_str(), why))?;
        Ok(())
    }

    fn target_of(&self, clone: &Path, branch: &str, head: Option<&CommitSha>) -> String {
        if let Some(head) = head.filter(|head| self.git.has_commit(clone, head)) {
            head.to_string()
        } else {
            format!("refs/remotes/origin/{branch}")
        }
    }

    pub fn ensure(
        &self,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: Option<&CommitSha>,
        live: bool,
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_fetch(repo, &[branch])?;
        let place = self.state.pr_worktree(pr);
        let broken = |why| repo_said(repo.name.as_str(), why);
        let target = self.target_of(&clone, branch, head);
        if place.join(".git").exists() {
            let at = self.git.head(&place).map_err(broken)?;
            let wanted = self
                .git
                .resolve(&clone, &target)
                .ok_or_else(|| broken(Failed::Said(format!("no {target} in the clone"))))?;
            if at != wanted {
                require_clean(self.git, &place, live)?;
                self.git.detach(&place, &target).map_err(broken)?;
            }
            return Ok(place);
        }
        self.worktree_added(repo, &clone, &place, &target)?;
        Ok(place)
    }

    pub fn leftovers_checked(
        &self,
        pr: &PrKey,
        head: Option<&CommitSha>,
        scope: Leftovers,
    ) -> Result<Vec<String>, Failed> {
        let place = self.state.pr_worktree(pr);
        if !place.join(".git").exists() {
            return Ok(Vec::new());
        }
        if scope == Leftovers::OffHead {
            if let Some(head) = head {
                if self.git.head(&place)? == *head {
                    return Ok(Vec::new());
                }
            }
        }
        self.git.files(&place, Files::Changed)
    }

    pub fn leftovers(&self, pr: &PrKey, head: Option<&CommitSha>, scope: Leftovers) -> Vec<String> {
        self.leftovers_checked(pr, head, scope).unwrap_or_default()
    }

    fn held(
        &self,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: Option<&CommitSha>,
    ) -> Result<(PathBuf, String), CheckoutsError> {
        let clone = self.clone_fetch(repo, &[branch])?;
        let place = self.state.pr_worktree(pr);
        if !place.join(".git").exists() {
            return Err(CheckoutsError::NoCheckout(repo.name.to_string()));
        }
        Ok((place, self.target_of(&clone, branch, head)))
    }

    pub fn keep(
        &self,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: Option<&CommitSha>,
    ) -> Result<PathBuf, CheckoutsError> {
        let (place, target) = self.held(repo, pr, branch, head)?;
        let broken = |why| repo_said(repo.name.as_str(), why);
        let old = self.git.head(&place).map_err(broken)?;
        let Some(aside) = self.git.set_aside(&place, SetAside::All).map_err(broken)? else {
            return Err(CheckoutsError::NothingToKeep(repo.name.to_string()));
        };
        let moved = self
            .git
            .detach(&place, &target)
            .and_then(|()| self.git.bring_back(&place, &aside, false));
        if moved.is_err() {
            self.git.reset_hard(&place).or_log("reset checkout");
            self.git.remove_untracked(&place).or_log("clean checkout");
            self.git.detach(&place, old.as_str()).map_err(broken)?;
            self.git.bring_back(&place, &aside, true).map_err(broken)?;
            return Err(CheckoutsError::Clash(repo.name.to_string()));
        }
        self.git.add_all(&place).map_err(broken)?;
        Ok(place)
    }

    pub fn throw_away(
        &self,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: Option<&CommitSha>,
        now: i64,
    ) -> Result<PathBuf, CheckoutsError> {
        let (place, target) = self.held(repo, pr, branch, head)?;
        let broken = |why| repo_said(repo.name.as_str(), why);
        let name = format!("{}{}", leftovers_mark(pr), clock::stamp(now));
        self.git
            .set_aside(&place, SetAside::Named(name))
            .map_err(broken)?;
        self.git.force_detach(&place, &target).map_err(broken)?;
        self.git.remove_untracked(&place).map_err(broken)?;
        Ok(place)
    }

    pub fn all(&self) -> Vec<(RepoName, PrNumber, PathBuf)> {
        self.state.pr_worktrees()
    }

    pub fn remove(&self, repo: &Repo, pr: &PrKey) -> Result<(), CheckoutsError> {
        self.drop_leftovers(&self.clone_dir(repo), pr)?;
        self.drop_worktree(repo, &self.state.pr_worktree(pr))
    }

    pub fn alone(state: &StateDir, repo: &RepoName) -> Result<FileLock, CheckoutsError> {
        let folder = state.checkouts().join(".repos");
        fs::create_dir_all(&folder).map_err(|why| CheckoutsError::NotMade {
            folder: folder.clone(),
            why,
        })?;
        Ok(FileLock::wait(&folder.join(format!("{repo}.lock")))?)
    }

    pub fn stands(state: &StateDir, repo: &RepoName, place: &Path) -> Result<bool, CheckoutsError> {
        let _alone = Self::alone(state, repo)?;
        Ok(place.join(".git").exists())
    }

    pub fn remove_ticket<E: From<CheckoutsError>>(
        &self,
        repo: &Repo,
        key: &TicketKey,
        still_goes: impl FnOnce() -> Result<bool, E>,
    ) -> Result<TicketCheckout, E> {
        let place = self.state.ticket_worktree(&repo.name, key);
        let made = place.join(".git").exists();
        let held = if made {
            OnlyHere::of(self.git, &place)
                .map_err(|why| CheckoutsError::from(GitError::Git(said(why))))?
        } else {
            Self::holds_file(&place).then_some(OnlyHere::Change)
        };
        if let Some(own) = held {
            return Ok(TicketCheckout::Holds(own));
        }
        if !still_goes()? {
            return Ok(TicketCheckout::InUse);
        }
        if made {
            self.git
                .drop_clean_worktree(&self.clone_dir(repo), &place)
                .map_err(|why| CheckoutsError::from(GitError::Git(not_removed(why))))?;
        } else {
            Self::empty_dropped(&place)?;
        }
        Ok(TicketCheckout::Removed)
    }

    fn drop_leftovers(&self, clone: &Path, pr: &PrKey) -> Result<(), CheckoutsError> {
        if !clone.join(".git").exists() {
            return Ok(());
        }
        let mark = leftovers_mark(pr);
        let broken = |why| repo_said(pr.repo(), why);
        let mine: Vec<Aside> = self
            .git
            .stashes(clone)
            .map_err(broken)?
            .into_iter()
            .filter(|(_, subject)| subject.contains(&mark))
            .map(|(aside, _)| aside)
            .collect();
        for aside in mine.iter().rev() {
            self.git.drop_stash(clone, aside).map_err(broken)?;
        }
        Ok(())
    }

    fn empty_dropped(place: &Path) -> Result<(), CheckoutsError> {
        Self::without_files(place).map_err(|why| CheckoutsError::NotRemoved {
            at: place.to_string_lossy().into_owned(),
            why,
        })
    }

    fn without_files(place: &Path) -> std::io::Result<()> {
        for entry in fs::read_dir(place)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                Self::without_files(&entry.path())?;
            }
        }
        fs::remove_dir(place)
    }

    pub(crate) fn drop_worktree(&self, repo: &Repo, place: &Path) -> Result<(), CheckoutsError> {
        let clone = self.clone_dir(repo);
        if self.git.remove_worktree(&clone, place).is_err() {
            fs::remove_dir_all(place).map_err(|why| CheckoutsError::NotRemoved {
                at: place.to_string_lossy().into_owned(),
                why,
            })?;
            self.git.prune_worktrees(&clone);
        }
        Ok(())
    }
}

pub const UNSAVED: &str = "Unsaved changes left from an earlier session";
pub const FIX_STOPPED: &str = "The fix session did not start";
pub const REBASE_STOPPED: &str = "Auto-rebase stopped";
pub const LEFTOVERS_ACT: &str = "Set aside or Keep, in the ⋯ menu";
pub fn leftovers_block(what: &str) -> String {
    format!("Leftover files block the {what}")
}
pub const FIX_STARTED: &str = "fixstarts";
pub const REFUSED: &str = "rebase-refused";

pub struct Refused {
    pub count: u32,
    pub since: i64,
    pub why: String,
}

impl Refused {
    fn read(note: &str) -> Option<Refused> {
        let mut parts = note.splitn(3, '\t');
        Some(Refused {
            count: parts.next()?.parse().ok()?,
            since: parts.next()?.parse().ok()?,
            why: parts.next()?.to_string(),
        })
    }

    fn note(&self) -> String {
        format!("{}\t{}\t{}", self.count, self.since, self.why)
    }

    pub fn count(conn: &mut Db, key: &str, why: &str, now: i64) {
        let before = keep::Keep::on(conn)
            .note_get(REFUSED, key)
            .ok()
            .flatten()
            .and_then(|note| Refused::read(&note))
            .filter(|one| one.why == why);
        let kept = Refused {
            count: before.as_ref().map_or(1, |one| one.count + 1),
            since: before.map_or(now, |one| one.since),
            why: why.to_string(),
        };
        keep::Keep::on(conn)
            .note_put(REFUSED, key, &kept.note())
            .or_log("checkout refused note");
    }

    pub fn clear(conn: &mut Db, key: &str) {
        keep::Keep::on(conn)
            .note_del(REFUSED, key)
            .or_log("checkout refused note");
    }

    pub fn listed(conn: &impl AsRx) -> Vec<(String, Refused)> {
        keep::Keep::on(conn)
            .notes(REFUSED)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(key, note)| Some((key, Refused::read(&note)?)))
            .collect()
    }
}

fn leftovers_mark(pr: &PrKey) -> String {
    format!("pr-watch: {pr} leftovers ")
}

#[cfg(test)]
#[path = "tests/checkouts.rs"]
pub(crate) mod tests;
