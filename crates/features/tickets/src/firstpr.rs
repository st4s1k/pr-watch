//! A ticket's first PR, on its build session's staged word (`prw pr-staged <KEY>`). The session stages its change in the
//! ticket's folder and writes a commit message file, a title and a description file; PR Watch makes the branch (named
//! after the key) from the base the plan names, commits, pushes the branch and opens the PR, ready for review and never a
//! draft. A session never runs git switch, git commit or git push. A second word opens no second PR. A part of the
//! ticket in another repo (`prw pr-staged <KEY>@<repo>`, `parts.rs`) does the same in its own repo, with no step of its
//! own and its base in `notes-<repo>.md`.
use crate::{Error, FirstPrError, InstructionsError};
use prw_core::config::Settings;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::github::{Github, Wrote};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{log, paths, settings};

use crate::moves::Moves;
use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::words::Words;
use crate::work::Work;

/// What the session wrote: the PR's title, the commit message's file and the description's file.
pub struct FirstPr<'a> {
    pub title: &'a str,
    pub message_file: &'a str,
    pub body_file: &'a str,
}

impl FirstPr<'_> {
    /// The base the plan names, in its `Base:` line (`Base: main, nothing it needs is only in an open PR`); a part names
    /// its own in its notes.
    pub(crate) fn base_named(state_dir: &StateDir, key: &str) -> Option<String> {
        let file = match key.split_once('@') {
            Some((_, repo)) => format!("notes-{repo}.md"),
            None => "plan.md".into(),
        };
        let plan = std::fs::read_to_string(state_dir.ticket_work(key).join(file)).ok()?;
        let line = plan
            .lines()
            .find_map(|line| line.trim().strip_prefix("Base:"))?;
        let word = line
            .split(|c: char| c.is_whitespace() || c == ',')
            .find(|word| !word.is_empty())?
            .trim_matches(['`', '"', '\'']);
        Some(word.strip_prefix("origin/").unwrap_or(word).to_string())
    }

    /// The title with the ticket's key in it: the PR is found for its ticket by the key.
    fn titled(key: &str, title: &str) -> String {
        if title.to_lowercase().contains(&key.to_lowercase()) {
            title.trim().to_string()
        } else {
            format!("[{key}] {}", title.trim())
        }
    }

    fn file(path: &str, what: &str) -> Result<PathBuf, FirstPrError> {
        let path = PathBuf::from(path);
        if path.is_file() {
            Ok(path)
        } else {
            Err(FirstPrError::Refused(format!(
                "{what} {} is not a file",
                path.display()
            )))
        }
    }

    /// The PR already open for `key` in `repo` (any repo when none is given), as `<repo>#<number>`.
    pub(crate) fn open_one(conn: &Connection, key: &str, repo: &str) -> Option<String> {
        Pr::by_ticket(conn)
            .get(key)?
            .iter()
            .find(|pr| (repo.is_empty() || pr.repo == repo) && pr.open())
            .map(Pr::key)
    }

    /// The branch is made from the base in the folder, the staged change committed on it: nothing is lost when the base
    /// moves the folder's head. A branch made and committed by an earlier word that failed later is taken as it is.
    fn commit(
        git: &Git,
        folder: &Path,
        branch: &str,
        base: &str,
        message: &Path,
    ) -> Result<(), FirstPrError> {
        git.run(folder, &["fetch", "--quiet", "origin"])?;
        let target = format!("origin/{base}");
        let to = git
            .run(folder, &["rev-parse", "--verify", "--quiet", &target])
            .map_err(|_| {
                FirstPrError::Refused(format!(
                "the base {base} is not on origin: name a branch there in the plan's `Base:` line"
            ))
            })?;
        let staged = git.run(folder, &["diff", "--cached", "--quiet"]).is_err();
        let ahead = git
            .run(folder, &["rev-list", "--count", &format!("{target}..HEAD")])
            .map_or(0, |count| count.parse::<u32>().unwrap_or(0));
        if !staged && ahead == 0 {
            return Err(FirstPrError::Refused(format!(
                "nothing is staged in {}: `git add` the change first",
                folder.display()
            )));
        }
        let on = git
            .run(folder, &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_default();
        if on != branch {
            // the staged change goes with the folder to the branch, even when the base is somewhere else than its head
            let head = git.run(folder, &["rev-parse", "HEAD"])?;
            let carry = staged && head != to;
            if carry {
                git.run(folder, &["stash", "push", "--quiet"])?;
            }
            git.run(
                folder,
                &["checkout", "--quiet", "--no-track", "-B", branch, &target],
            )?;
            if carry {
                git.run(folder, &["stash", "pop", "--quiet", "--index"])
                    .map_err(|why| {
                        FirstPrError::Refused(format!(
                            "the staged change does not fit on {base}: {}",
                            said(why)
                        ))
                    })?;
            }
        }
        if staged {
            let message = message.to_string_lossy();
            git.run(folder, &["commit", "--quiet", "-F", &message])?;
        }
        Ok(())
    }

    /// `gh pr create` for the branch, ready for review: the PR's address.
    fn create(
        watched: &settings::Repo,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
    ) -> Result<String, FirstPrError> {
        let wrote = Github::find()?.create_pr(watched, branch, base, title, body);
        let again = matches!(wrote, Wrote::Unsure(_) | Wrote::Unreached(_));
        wrote.landed().map_err(|why| {
            if again {
                FirstPrError::TryAgain(why)
            } else {
                FirstPrError::Github(why)
            }
        })
    }

    /// The address of the open PR on `branch` that GitHub has, when the check has not shown it yet.
    fn listed(watched: &settings::Repo, branch: &str) -> Result<Option<String>, FirstPrError> {
        Ok(Github::find()?.open_pr_on(watched, branch)?)
    }

    /// The base the folder's branch is made from (`named`, else the remote's head), the staged change committed on it and
    /// the branch pushed: git, and the base for the PR. A push that failed says "say the word again".
    fn pushed(
        folder: &Path,
        named: Option<String>,
        branch: &str,
        message: &Path,
    ) -> Result<(Git, String), FirstPrError> {
        let git = Git::find()?;
        let base = named.unwrap_or_else(|| {
            git.run(
                folder,
                &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
            )
            .map(|head| head.trim_start_matches("origin/").to_string())
            .unwrap_or_else(|_| "main".into())
        });
        Self::commit(&git, folder, branch, &base, message)?;
        git.run(
            folder,
            &[
                "push",
                "--quiet",
                "-u",
                "origin",
                &format!("{branch}:{branch}"),
            ],
        )
        .map_err(|why| {
            FirstPrError::Refused(format!(
                "the push of {branch} failed, say the word again: {}",
                said(why)
            ))
        })?;
        Ok((git, base))
    }

    /// The first PR of `key` (a ticket, or a part `<KEY>@<repo>`), opened: its address. Where the PR is open already it
    /// opens none.
    pub fn open(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Connection,
        key: &str,
        session: &str,
        now: i64,
    ) -> Result<String, Error> {
        let ticket = paths::ticket_of(key);
        let part = ticket != key;
        let step = Ticket::of(conn, ticket).kept_state().map(String::from);
        let Some(here) = Work::of(conn, key).filter(|here| !here.repo.is_empty()) else {
            return Err(Error::Refused(format!(
                "{key} has no repo and no folder yet: nothing to open a PR from"
            )));
        };
        let open = Self::open_one(conn, ticket, &here.repo);
        // a PR really open is what a second word meets; a ticket on pr with none (its step said before the PR) gets it
        if let Some(pr) = open {
            if part || step.as_deref() == Some("pr") {
                return Ok(format!("{key}: {pr} is open, no second PR"));
            }
        }
        if !part {
            match step.as_deref() {
                Some("pr" | "test") => {}
                other => {
                    return Err(Error::Refused(format!(
                        "{key} is in {}: say `prw step {key} test` first",
                        other.unwrap_or("no step")
                    )))
                }
            }
        }
        if self.title.trim().is_empty() {
            return Err(Error::Refused(
                "the PR needs a title: --title \"<summary>\"".into(),
            ));
        }
        let (message, body) = (
            Self::file(self.message_file, "the commit message")?,
            Self::file(self.body_file, "the description")?,
        );
        let watched = Settings::of(state_dir)
            .repo(&here.repo)
            .ok_or_else(|| InstructionsError::NotYourRepo(here.repo.to_string()))?;
        // on pr with no PR in the table: the PR of an earlier word may be there before the check shows it
        if step.as_deref() == Some("pr") {
            if let Some(url) = Self::listed(&watched, here.branch_or(ticket))? {
                return Ok(format!("{key}: {url} is open, no second PR"));
            }
        }
        let folder = PathBuf::from(&here.folder);
        if !folder.join(".git").exists() {
            return Err(Error::Refused(format!(
                "{} is no worktree of {}",
                folder.display(),
                here.repo
            )));
        }
        let branch = here.branch_or(ticket);
        let (git, base) =
            Self::pushed(&folder, Self::base_named(state_dir, key), branch, &message)?;
        let address = Self::create(
            &watched,
            branch,
            &base,
            &Self::titled(ticket, self.title),
            &body,
        )?;
        if !part && !here.branch.is_empty() {
            // a fix PR after a reopen: the merge is to close the ticket again
            Moves::reopened(conn, ticket);
        }
        // the PR's own fix session works in a worktree of its own: this one lets go of the branch
        let _ = git.run(&folder, &["checkout", "--quiet", "--detach"]);
        if !part && step.as_deref() != Some("pr") {
            Words { session, key }.reached(reg, conn, "pr", now)?;
        }
        log::action(&format!("tickets: {key}: PR opened {address}"));
        Ok(format!("{key}: PR opened {address}"))
    }
}
