//! PR Watch's own checkouts in the state folder: one clone per repo (`checkouts/.repos/<repo>`) and one worktree per
//! PR (`checkouts/<repo>-<pr>`), detached at the head its owner read. A worktree goes once its PR ended and no
//! session runs in it. Your own folders are never touched.
use std::fs;
use std::path::{Path, PathBuf};

use crate::clock;
use crate::git::{said, Failed, Git};
use crate::github::Github;
use crate::keep;
use crate::prkey::PrKey;
use crate::settings::Repo;
use crate::statedir::StateDir;
use crate::store::Connection;
use crate::{CheckoutsError, GitError};

/// An https remote that finds no login is asked once more with gh as the credential helper.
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

/// A failed git call, with the name of the repo in front.
fn repo_said(repo: &str, why: Failed) -> CheckoutsError {
    GitError::Git(format!("{repo}: {}", said(why))).into()
}

/// The folders of PR Watch's own checkouts in one state folder.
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

    /// The PR's worktree, `<repo>-<number>`.
    pub fn pr_worktree(&self, pr: &PrKey) -> PathBuf {
        self.state
            .checkouts()
            .join(format!("{}-{}", pr.repo(), pr.number()))
    }

    /// The repo's clone, made if it is not there, with `branches` fetched into `refs/remotes/origin/`.
    pub fn clone_fetch(
        &self,
        git: &Git,
        repo: &Repo,
        branches: &[&str],
    ) -> Result<PathBuf, CheckoutsError> {
        let tracking: Vec<String> = branches
            .iter()
            .map(|branch| format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"))
            .collect();
        self.clone_fetch_specs(git, repo, &tracking)
    }

    /// The repo's clone with PR `number`'s head (GitHub keeps it, merged or not) fetched into `refs/remotes/pr/<number>`.
    pub fn clone_fetch_pr(
        &self,
        git: &Git,
        repo: &Repo,
        number: u64,
    ) -> Result<PathBuf, CheckoutsError> {
        let spec = format!("+refs/pull/{number}/head:refs/remotes/pr/{number}");
        self.clone_fetch_specs(git, repo, &[spec])
    }

    fn clone_fetch_specs(
        &self,
        git: &Git,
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
            // A cut-off clone leaves a folder behind: git refuses to clone into it.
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

    /// The commit the PR's worktree is moved to: `head` when the clone has it, else the branch's tip.
    fn target_of(git: &Git, clone: &Path, branch: &str, head: &str) -> String {
        let have = format!("{head}^{{commit}}");
        if !head.is_empty() && git.run(clone, &["cat-file", "-e", &have]).is_ok() {
            head.to_string()
        } else {
            format!("refs/remotes/origin/{branch}")
        }
    }

    /// The worktree of the PR at `head` on `branch`: the clone made and fetched first, the worktree added (or, when it
    /// is there and clean, moved to `head`). A worktree with changes that is not at `head` is left as it is: with a
    /// `live` session in it its owner is working there, else the changes are left from an earlier session and the
    /// press of Keep or Throw away (`keep`, `throw_away`) moves it.
    pub fn ensure(
        &self,
        git: &Git,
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

    /// The files of the PR's worktree that hold unsaved changes while it is not at `head`: what Keep or Throw away has to
    /// move. Empty when there is nothing to move.
    pub fn leftovers(&self, git: &Git, pr: &PrKey, head: &str) -> Vec<String> {
        let place = self.pr_worktree(pr);
        if !place.join(".git").exists()
            || git
                .run(&place, &["rev-parse", "HEAD"])
                .is_ok_and(|at| at == head)
        {
            return Vec::new();
        }
        // a reader: git must not lock the index to save refreshed file data, a press of Throw away needs that lock
        let all = [
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ];
        // the answer as it is: its lines start with two status letters, which a trim would eat
        let Ok((_, out)) = git.read(&place, &all, &[]) else {
            return Vec::new();
        };
        out.lines()
            .filter_map(|line| line.get(3..))
            .map(String::from)
            .collect()
    }

    /// The PR's worktree and the commit it is moved to, for a press on its unsaved changes.
    fn held(
        &self,
        git: &Git,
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

    /// Keep: the unsaved changes move onto `head` and are staged. Changes that clash with the head say so and leave the
    /// worktree as it was.
    pub fn keep(
        &self,
        git: &Git,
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
            // The pop stopped half way (the stash stays): back to the old head with its changes as they were.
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

    /// Set aside (the card's Throw away): the unsaved changes are saved in a git stash of the PR's copy until its PR is
    /// merged (`remove`), then the worktree moves to `head`.
    pub fn throw_away(
        &self,
        git: &Git,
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

    /// The worktrees there are: (repo name, PR number, folder).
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

    /// Remove the PR's worktree, and the stashes Throw away made of its leftovers.
    pub fn remove(&self, git: &Git, repo: &Repo, pr: &PrKey) -> Result<(), CheckoutsError> {
        Self::drop_leftovers(git, &self.clone_dir(repo), pr)?;
        self.drop_worktree(git, repo, &self.pr_worktree(pr))
    }

    /// A ticket's own worktree, `checkouts/tickets/<repo>-<KEY>`: detached at the repo's default branch, made once and
    /// then left as its session has it. The PRs' list (`Checkouts::all`) does not see it.
    pub fn for_ticket(&self, git: &Git, repo: &Repo, key: &str) -> Result<PathBuf, CheckoutsError> {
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

    /// Remove a ticket's worktree.
    pub fn remove_ticket(&self, git: &Git, repo: &Repo, key: &str) -> Result<(), CheckoutsError> {
        self.drop_worktree(git, repo, &self.ticket_worktree(&repo.name, key))
    }

    /// Drop the stashes of the PR's leftovers. The clone holds every worktree's stashes; the highest number goes first so
    /// the others keep theirs.
    fn drop_leftovers(git: &Git, clone: &Path, pr: &PrKey) -> Result<(), CheckoutsError> {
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

    fn drop_worktree(&self, git: &Git, repo: &Repo, place: &Path) -> Result<(), CheckoutsError> {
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

/// What `ensure` says of a worktree with changes that no session works in.
pub const UNSAVED: &str = "Unsaved changes left from an earlier session";
/// How the reason of a PR in Your call starts when a fix start failed 3 times, or a rebase was stopped: the card's
/// Throw away reads them to know where the PR goes on.
pub const FIX_STOPPED: &str = "The fix session did not start";
pub const REBASE_STOPPED: &str = "Auto-rebase stopped";
/// Where to act on a PR whose leftover files block its fix or its rebase.
pub const LEFTOVERS_ACT: &str = "Set aside or Keep, in the ⋯ menu";
/// What the card and a refused press say of a PR whose leftover files block `what` (the fix, the rebase).
pub fn leftovers_block(what: &str) -> String {
    format!("Leftover files block the {what}")
}
/// The note of how many fix sessions PR Watch started for one fix job (key: the fix job); the card in Your call says it.
pub const FIX_STARTED: &str = "fixstarts";
/// The note of a rebase or a conflict start that checks refused in a row (key: the PR); Health lists it from the second.
pub const REFUSED: &str = "rebase-refused";

/// What the `REFUSED` note keeps: how many checks in a row refused for `why`, and since when.
pub struct Refused {
    pub count: u32,
    pub since: i64,
    pub why: String,
}

impl Refused {
    /// None for a note that is not one.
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

    /// One more check refused `key` for `why`, at `now`: the same reason as before adds one, another starts at 1.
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

    /// Nothing refuses `key` now.
    pub fn clear(conn: &mut Connection, key: &str) {
        let _ = keep::Keep::on(conn).note_del(REFUSED, key);
    }

    /// Each PR a check refused, with what is kept of it: (key, the refusal), by key.
    pub fn listed(conn: &Connection) -> Vec<(String, Refused)> {
        keep::Keep::on(conn)
            .notes(REFUSED)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(key, note)| Some((key, Refused::read(&note)?)))
            .collect()
    }
}

/// The stash name of the PR's leftovers: the word `drop_leftovers` looks for, with its space so #16 never matches #167.
fn leftovers_mark(pr: &PrKey) -> String {
    format!("pr-watch: {pr} leftovers ")
}

#[cfg(test)]
#[path = "tests/checkouts.rs"]
mod tests;
