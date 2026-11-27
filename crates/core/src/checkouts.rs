use std::fs;
use std::path::{Path, PathBuf};

use crate::branches::Branches;
use crate::clock;
use crate::git::{said, Failed};
use crate::gitcli::GitCli;
use crate::github::Github;
use crate::keep;
use crate::prkey::PrKey;
use crate::settings::Repo;
use crate::statedir::StateDir;
use crate::store::Connection;
use crate::{CheckoutsError, GitError};

fn with_gh_helper(args: &[&str]) -> Vec<String> {
    [
        "-c",
        "credential.helper=",
        "-c",
        "credential.helper=!gh auth git-credential",
    ]
    .into_iter()
    .chain(args.iter().copied())
    .map(String::from)
    .collect()
}

fn repo_said(repo: &str, why: Failed) -> CheckoutsError {
    GitError::Git(format!("{repo}: {}", said(why))).into()
}

pub struct Checkouts<'a> {
    state: &'a StateDir,
}

impl<'a> Checkouts<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn clone_dir(&self, repo: &Repo) -> PathBuf {
        self.state.checkouts().join(".repos").join(&repo.name)
    }

    pub fn pr_worktree(&self, pr: &PrKey) -> PathBuf {
        self.state
            .checkouts()
            .join(format!("{}-{}", pr.repo(), pr.number()))
    }

    pub fn clone_fetch(
        &self,
        git: &GitCli,
        repo: &Repo,
        branches: &[&str],
    ) -> Result<PathBuf, CheckoutsError> {
        let tracking: Vec<String> = branches
            .iter()
            .map(|branch| format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"))
            .collect();
        self.clone_fetch_specs(git, repo, &tracking)
    }

    pub fn clone_fetch_pr(
        &self,
        git: &GitCli,
        repo: &Repo,
        number: u64,
    ) -> Result<PathBuf, CheckoutsError> {
        let spec = format!("+refs/pull/{number}/head:refs/remotes/pr/{number}");
        self.clone_fetch_specs(git, repo, &[spec])
    }

    fn clone_fetch_specs(
        &self,
        git: &GitCli,
        repo: &Repo,
        tracking: &[String],
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_dir(repo);
        let broken = |why| repo_said(&repo.name, why);
        if !clone.join(".git").exists() {
            let folder = clone.parent().expect("the clones' folder");
            fs::create_dir_all(folder).map_err(|why| CheckoutsError::NotMade {
                folder: folder.to_path_buf(),
                why,
            })?;
            let _ = fs::remove_dir_all(&clone);
            let target = clone.to_string_lossy().into_owned();
            Github::find()
                .map_err(|why| GitError::Git(format!("{}: {why}", repo.name)))?
                .clone_repo(repo, &target)
                .map_err(broken)?;
        }
        let mut fetch = vec!["fetch", "--quiet", "origin"];
        fetch.extend(tracking.iter().map(String::as_str));
        if let Err(failure) = git.run(&clone, &fetch) {
            let https = git
                .run(&clone, &["config", "remote.origin.url"])
                .is_ok_and(|url| url.starts_with("https://"));
            if !https {
                return Err(broken(failure));
            }
            let retry = with_gh_helper(&fetch);
            let retry: Vec<&str> = retry.iter().map(String::as_str).collect();
            git.run_env(&clone, &retry, &[("GH_HOST", repo.host_or_default())])
                .map_err(broken)?;
        }
        Ok(clone)
    }

    fn target_of(git: &GitCli, clone: &Path, branch: &str, head: &str) -> String {
        let have = format!("{head}^{{commit}}");
        if !head.is_empty() && git.run(clone, &["cat-file", "-e", &have]).is_ok() {
            head.to_string()
        } else {
            format!("refs/remotes/origin/{branch}")
        }
    }

    pub fn ensure(
        &self,
        git: &GitCli,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: &str,
        live: bool,
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_fetch(git, repo, &[branch])?;
        let place = self.pr_worktree(pr);
        let broken = |why| repo_said(&repo.name, why);
        let target = Self::target_of(git, &clone, branch, head);
        if place.join(".git").exists() {
            let at = git.run(&place, &["rev-parse", "HEAD"]).map_err(broken)?;
            let wanted = git.run(&clone, &["rev-parse", &target]).map_err(broken)?;
            if at != wanted {
                let dirty = git
                    .run(&place, &["--no-optional-locks", "status", "--porcelain"])
                    .map_err(broken)?;
                if !dirty.is_empty() {
                    return Err(if live {
                        CheckoutsError::OwnerWorking(place)
                    } else {
                        CheckoutsError::Unsaved(place)
                    });
                }
                git.run(&place, &["checkout", "--quiet", "--detach", &target])
                    .map_err(broken)?;
            }
            return Ok(place);
        }
        let _ = git.run(&clone, &["worktree", "prune"]);
        let at = place.to_string_lossy().into_owned();
        git.run(
            &clone,
            &["worktree", "add", "--quiet", "--detach", &at, &target],
        )
        .map_err(broken)?;
        Ok(place)
    }

    pub fn leftovers(&self, git: &GitCli, pr: &PrKey, head: &str) -> Vec<String> {
        let place = self.pr_worktree(pr);
        if !place.join(".git").exists()
            || git
                .run(&place, &["rev-parse", "HEAD"])
                .is_ok_and(|at| at == head)
        {
            return Vec::new();
        }
        let all = [
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ];
        let Ok((_, out)) = git.read(&place, &all, &[]) else {
            return Vec::new();
        };
        out.lines()
            .filter_map(|line| line.get(3..))
            .map(String::from)
            .collect()
    }

    fn held(
        &self,
        git: &GitCli,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: &str,
    ) -> Result<(PathBuf, String), CheckoutsError> {
        let clone = self.clone_fetch(git, repo, &[branch])?;
        let place = self.pr_worktree(pr);
        if !place.join(".git").exists() {
            return Err(CheckoutsError::NoCheckout(repo.name.clone()));
        }
        Ok((place, Self::target_of(git, &clone, branch, head)))
    }

    pub fn keep(
        &self,
        git: &GitCli,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: &str,
    ) -> Result<PathBuf, CheckoutsError> {
        let (place, target) = self.held(git, repo, pr, branch, head)?;
        let broken = |why| repo_said(&repo.name, why);
        let old = git.run(&place, &["rev-parse", "HEAD"]).map_err(broken)?;
        git.run(&place, &["stash", "push", "--quiet", "--include-untracked"])
            .map_err(broken)?;
        let moved = git
            .run(&place, &["checkout", "--quiet", "--detach", &target])
            .and_then(|_| git.run(&place, &["stash", "pop", "--quiet"]));
        if moved.is_err() {
            let _ = git.run(&place, &["reset", "--hard", "--quiet"]);
            let _ = git.run(&place, &["clean", "--force", "-d", "--quiet"]);
            git.run(&place, &["checkout", "--quiet", "--detach", &old])
                .map_err(broken)?;
            git.run(&place, &["stash", "pop", "--quiet", "--index"])
                .map_err(broken)?;
            return Err(CheckoutsError::Clash(repo.name.clone()));
        }
        git.run(&place, &["add", "--all"]).map_err(broken)?;
        Ok(place)
    }

    pub fn throw_away(
        &self,
        git: &GitCli,
        repo: &Repo,
        pr: &PrKey,
        branch: &str,
        head: &str,
    ) -> Result<PathBuf, CheckoutsError> {
        let (place, target) = self.held(git, repo, pr, branch, head)?;
        let broken = |why| repo_said(&repo.name, why);
        let name = format!("{}{}", leftovers_mark(pr), clock::stamp(clock::now()));
        git.run(
            &place,
            &[
                "stash",
                "push",
                "--quiet",
                "--include-untracked",
                "-m",
                &name,
            ],
        )
        .map_err(broken)?;
        git.run(
            &place,
            &["checkout", "--quiet", "--force", "--detach", &target],
        )
        .map_err(broken)?;
        git.run(&place, &["clean", "--force", "-d", "--quiet"])
            .map_err(broken)?;
        Ok(place)
    }

    pub fn all(&self) -> Vec<(String, u64, PathBuf)> {
        let Ok(entries) = fs::read_dir(self.state.checkouts()) else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let (repo, number) = name.rsplit_once('-')?;
                Some((repo.to_string(), number.parse().ok()?, entry.path()))
            })
            .collect()
    }

    pub fn remove(&self, git: &GitCli, repo: &Repo, pr: &PrKey) -> Result<(), CheckoutsError> {
        Self::drop_leftovers(git, &self.clone_dir(repo), pr)?;
        self.drop_worktree(git, repo, &self.pr_worktree(pr))
    }

    pub fn for_ticket(
        &self,
        git: &GitCli,
        repo: &Repo,
        key: &str,
    ) -> Result<PathBuf, CheckoutsError> {
        let clone = self.clone_fetch(git, repo, &[])?;
        let place = self.ticket_worktree(&repo.name, key);
        if place.join(".git").exists() {
            return Ok(place);
        }
        let broken = |why| repo_said(&repo.name, why);
        let target = git
            .run(
                &clone,
                &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
            )
            .unwrap_or_else(|_| "origin/main".into());
        let _ = git.run(&clone, &["worktree", "prune"]);
        let at = place.to_string_lossy().into_owned();
        git.run(
            &clone,
            &["worktree", "add", "--quiet", "--detach", &at, &target],
        )
        .map_err(broken)?;
        Ok(place)
    }

    pub fn ticket_worktree(&self, repo: &str, key: &str) -> PathBuf {
        self.state
            .checkouts()
            .join("tickets")
            .join(format!("{repo}-{key}"))
    }

    pub fn remove_ticket(
        &self,
        git: &GitCli,
        repo: &Repo,
        key: &str,
    ) -> Result<(), CheckoutsError> {
        self.drop_worktree(git, repo, &self.ticket_worktree(&repo.name, key))
    }

    fn drop_leftovers(git: &GitCli, clone: &Path, pr: &PrKey) -> Result<(), CheckoutsError> {
        if !clone.join(".git").exists() {
            return Ok(());
        }
        let mark = leftovers_mark(pr);
        let broken = |why| repo_said(pr.repo(), why);
        let list = git
            .run(clone, &["stash", "list", "--format=%gd\t%gs"])
            .map_err(broken)?;
        let mine: Vec<&str> = list
            .lines()
            .filter(|line| line.contains(&mark))
            .filter_map(|line| line.split('\t').next())
            .collect();
        for stash in mine.into_iter().rev() {
            git.run(clone, &["stash", "drop", "--quiet", stash])
                .map_err(broken)?;
        }
        Ok(())
    }

    fn drop_worktree(&self, git: &GitCli, repo: &Repo, place: &Path) -> Result<(), CheckoutsError> {
        let clone = self.clone_dir(repo);
        let at = place.to_string_lossy().into_owned();
        if git
            .run(&clone, &["worktree", "remove", "--force", &at])
            .is_err()
        {
            fs::remove_dir_all(place).map_err(|why| CheckoutsError::NotRemoved {
                at: at.clone(),
                why,
            })?;
            let _ = git.run(&clone, &["worktree", "prune"]);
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
