use std::fs;
use std::path::{Path, PathBuf};

use crate::keep;
use crate::store::Connection;
use crate::CheckoutsError;
use prw_core::branches::Branches;
use prw_core::git::{said, Failed, Files, Git};
use prw_core::GitError;
use prw_types::clock;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

fn repo_said(repo: &str, why: Failed) -> CheckoutsError {
    GitError::Git(format!("{repo}: {}", said(why))).into()
}

pub fn give_up_stopped(git: &dyn Git, place: &Path) {
    if !place.exists() {
        return;
    }
    if git.rebasing(place) {
        let _ = git.rebase_abort(place);
    }
    if git.merging(place) {
        let _ = git.merge_abort(place);
    }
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

#[derive(Clone, Copy)]
pub struct Checkouts<'a> {
    state: &'a StateDir,
    git: &'a dyn Git,
    branches: &'a dyn Branches,
}

impl<'a> Checkouts<'a> {
    pub fn new(state: &'a StateDir, git: &'a dyn Git, branches: &'a dyn Branches) -> Self {
        Self {
            state,
            git,
            branches,
        }
    }

    fn clone_dir(&self, repo: &Repo) -> PathBuf {
        self.state
            .checkouts()
            .join(".repos")
            .join(repo.name.as_str())
    }

    pub fn clone_fetch(&self, repo: &Repo, branches: &[&str]) -> Result<PathBuf, CheckoutsError> {
        let tracking: Vec<String> = branches
            .iter()
            .map(|branch| format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"))
            .collect();
        self.clone_fetch_specs(repo, &tracking)
    }

    pub fn clone_fetch_pr(&self, repo: &Repo, number: PrNumber) -> Result<PathBuf, CheckoutsError> {
        let spec = format!("+refs/pull/{number}/head:refs/remotes/pr/{number}");
        self.clone_fetch_specs(repo, &[spec])
    }

    fn clone_fetch_specs(
        &self,
        repo: &Repo,
        tracking: &[String],
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_dir(repo);
        let broken = |why| repo_said(repo.name.as_str(), why);
        if !clone.join(".git").exists() {
            if let Some(folder) = clone.parent() {
                fs::create_dir_all(folder).map_err(|why| CheckoutsError::NotMade {
                    folder: folder.to_path_buf(),
                    why,
                })?;
            }
            let _ = fs::remove_dir_all(&clone);
            let target = clone.to_string_lossy().into_owned();
            self.branches.clone_repo(repo, &target).map_err(broken)?;
        }
        if let Err(failure) = self.git.fetch(&clone, tracking) {
            let https = self
                .git
                .remote_url(&clone)
                .is_some_and(|url| url.starts_with("https://"));
            if !https {
                return Err(broken(failure));
            }
            self.git
                .fetch_with_gh(&clone, tracking, repo.host_or_default())
                .map_err(broken)?;
        }
        Ok(clone)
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
        self.git.prune_worktrees(&clone);
        self.git
            .add_worktree(&clone, &place, &target)
            .map_err(broken)?;
        Ok(place)
    }

    pub fn leftovers(&self, pr: &PrKey, head: Option<&CommitSha>) -> Vec<String> {
        let place = self.state.pr_worktree(pr);
        if !place.join(".git").exists()
            || head.is_some_and(|head| self.git.head(&place).is_ok_and(|at| at == *head))
        {
            return Vec::new();
        }
        self.git.files(&place, Files::Changed).unwrap_or_default()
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
        self.git.stash(&place).map_err(broken)?;
        let moved = self
            .git
            .detach(&place, &target)
            .and_then(|()| self.git.stash_pop(&place));
        if moved.is_err() {
            let _ = self.git.reset_hard(&place);
            let _ = self.git.remove_untracked(&place);
            self.git.detach(&place, old.as_str()).map_err(broken)?;
            self.git.stash_pop_index(&place).map_err(broken)?;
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
        self.git.stash_as(&place, &name).map_err(broken)?;
        self.git.force_detach(&place, &target).map_err(broken)?;
        self.git.remove_untracked(&place).map_err(broken)?;
        Ok(place)
    }

    pub fn all(&self) -> Vec<(prw_types::reponame::RepoName, PrNumber, PathBuf)> {
        let Ok(entries) = fs::read_dir(self.state.checkouts()) else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let (repo, number) = name.rsplit_once('-')?;
                Some((
                    repo.parse().ok()?,
                    PrNumber::new(number.parse().ok()?),
                    entry.path(),
                ))
            })
            .collect()
    }

    pub fn remove(&self, repo: &Repo, pr: &PrKey) -> Result<(), CheckoutsError> {
        self.drop_leftovers(&self.clone_dir(repo), pr)?;
        self.drop_worktree(repo, &self.state.pr_worktree(pr))
    }

    pub fn for_ticket(&self, repo: &Repo, key: &TicketKey) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_fetch(repo, &[])?;
        let place = self.state.ticket_worktree(&repo.name, key);
        if place.join(".git").exists() {
            return Ok(place);
        }
        let broken = |why| repo_said(repo.name.as_str(), why);
        let target = format!("origin/{}", self.git.default_branch(&clone));
        self.git.prune_worktrees(&clone);
        self.git
            .add_worktree(&clone, &place, &target)
            .map_err(broken)?;
        Ok(place)
    }

    pub fn remove_ticket(&self, repo: &Repo, key: &TicketKey) -> Result<(), CheckoutsError> {
        self.drop_worktree(repo, &self.state.ticket_worktree(&repo.name, key))
    }

    fn drop_leftovers(&self, clone: &Path, pr: &PrKey) -> Result<(), CheckoutsError> {
        if !clone.join(".git").exists() {
            return Ok(());
        }
        let mark = leftovers_mark(pr);
        let broken = |why| repo_said(pr.repo(), why);
        let mine: Vec<String> = self
            .git
            .stashes(clone)
            .map_err(broken)?
            .into_iter()
            .filter(|(_, subject)| subject.contains(&mark))
            .map(|(stash, _)| stash)
            .collect();
        for stash in mine.iter().rev() {
            self.git.drop_stash(clone, stash).map_err(broken)?;
        }
        Ok(())
    }

    fn drop_worktree(&self, repo: &Repo, place: &Path) -> Result<(), CheckoutsError> {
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

    pub fn count(conn: &mut Connection, key: &str, why: &str, now: i64) {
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
        let _ = keep::Keep::on(conn).note_put(REFUSED, key, &kept.note());
    }

    pub fn clear(conn: &mut Connection, key: &str) {
        let _ = keep::Keep::on(conn).note_del(REFUSED, key);
    }

    pub fn listed(conn: &Connection) -> Vec<(String, Refused)> {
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
mod tests;
