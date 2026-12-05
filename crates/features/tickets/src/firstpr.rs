use crate::{Error, FirstPrError, InstructionsError};
use prw_core::branches::Branches;
use prw_core::config::Settings;
use std::path::{Path, PathBuf};

use prw_core::git::said;
use prw_core::gitcli::GitCli;
use prw_core::github::{Github, Wrote};
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_core::{log, paths, settings};
use prw_pr::picture::Picture;

use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::words::Words;
use crate::work::Work;

pub struct FirstPr<'a> {
    pub title: &'a str,
    pub message_file: &'a str,
    pub body_file: &'a str,
}

impl FirstPr<'_> {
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

    pub(crate) fn open_one(conn: &Connection, key: &str, repo: &str) -> Option<String> {
        Pr::by_ticket(conn)
            .get(key)?
            .iter()
            .find(|pr| (repo.is_empty() || pr.repo == repo) && pr.open())
            .map(Pr::key)
    }

    fn default_branch(git: &GitCli, folder: &Path) -> String {
        git.run(
            folder,
            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        )
        .map_or_else(
            |_| "main".into(),
            |head| head.trim_start_matches("origin/").to_string(),
        )
    }

    fn commit(
        watched: &settings::Repo,
        git: &GitCli,
        folder: &Path,
        branch: &str,
        base: &str,
        message: &Path,
    ) -> Result<(), FirstPrError> {
        git.run(folder, &["fetch", "--quiet", "--prune", "origin"])?;
        let target = format!("origin/{base}");
        let to = git
            .run(folder, &["rev-parse", "--verify", "--quiet", &target])
            .map_err(|_| {
                FirstPrError::Refused(format!(
                    "the base {base} is not on origin. Change the plan's `Base:` line to main and say the word again."
                ))
            })?;
        if base != Self::default_branch(git, folder)
            && Github::find()?.base_merged(watched, base)?
        {
            return Err(FirstPrError::Refused(format!(
                "the base {base} has a merged PR. Change the plan's `Base:` line to main and say the word again."
            )));
        }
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

    fn listed(watched: &settings::Repo, branch: &str) -> Result<Option<String>, FirstPrError> {
        Ok(Github::find()?.open_pr_on(watched, branch)?)
    }

    fn keep_opened(
        conn: &mut Connection,
        repo: &str,
        address: &str,
        ticket: &str,
        now: i64,
    ) -> Result<(), Error> {
        if let Some((_, number)) = settings::Repo::pull_of(address) {
            let key = PrKey::new(repo, number).to_string();
            Picture::opened(conn, &key, ticket, now)?;
        }
        Ok(())
    }

    fn pushed(
        watched: &settings::Repo,
        folder: &Path,
        named: Option<String>,
        branch: &str,
        message: &Path,
    ) -> Result<(GitCli, String), FirstPrError> {
        let git = GitCli::find()?;
        let base = named.unwrap_or_else(|| Self::default_branch(&git, folder));
        Self::commit(watched, &git, folder, branch, &base, message)?;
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
        if !part && step.as_deref() == Some("pr") {
            if let Some(pr) = Self::open_one(conn, ticket, "") {
                return Ok(format!("{key}: {pr} is open, no second PR"));
            }
        }
        let Some(here) = Work::of(conn, key).filter(|here| !here.repo.is_empty()) else {
            return Err(Error::Refused(format!(
                "{key} has no repo and no folder yet: nothing to open a PR from"
            )));
        };
        let open = Self::open_one(conn, ticket, &here.repo);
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
            .ok_or_else(|| InstructionsError::NotYourRepo(here.repo.clone()))?;
        if step.as_deref() == Some("pr") {
            if let Some(url) = Self::listed(&watched, here.branch_or(ticket))? {
                Self::keep_opened(conn, &here.repo, &url, ticket, now)?;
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
        let (git, base) = Self::pushed(
            &watched,
            &folder,
            Self::base_named(state_dir, key),
            branch,
            &message,
        )?;
        let address = Self::create(
            &watched,
            branch,
            &base,
            &Self::titled(ticket, self.title),
            &body,
        )?;
        Self::keep_opened(conn, &here.repo, &address, ticket, now)?;
        let _ = git.run(&folder, &["checkout", "--quiet", "--detach"]);
        if !part && step.as_deref() != Some("pr") {
            Words { session, key }.reached(reg, conn, "pr", now)?;
        }
        log::action(&format!("tickets: {key}: PR opened {address}"));
        Ok(format!("{key}: PR opened {address}"))
    }
}
