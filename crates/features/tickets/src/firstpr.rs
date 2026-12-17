use crate::{Error, FirstPrError, InstructionsError};
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Git};
use prw_core::githost::Wrote;
use prw_core::log::OrLog;
use prw_core::{log, GitError, HostError};
use prw_pr::picture::Picture;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::{settings, RepoName, TicketKey};

use crate::prs::Pr;
use crate::ticket::Ticket;
use crate::words::Words;
use crate::work::Work;

pub struct FirstPr<'a> {
    pub title: &'a str,
    pub message_file: &'a str,
    pub body_file: &'a str,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
}

impl FirstPr<'_> {
    pub(crate) fn base_named(state_dir: &StateDir, key: &str) -> Option<String> {
        let (ticket, repo) = TicketKey::parse_unit(key).ok()?;
        let plan = std::fs::read_to_string(
            state_dir
                .ticket_work(&ticket)
                .join(Self::base_file(repo.as_ref())),
        )
        .ok()?;
        let line = plan
            .lines()
            .find_map(|line| line.trim().strip_prefix("Base:"))?;
        let word = line
            .split(|c: char| c.is_whitespace() || c == ',')
            .find(|word| !word.is_empty())?
            .trim_matches(['`', '"', '\'', '.', ';', ':']);
        Some(word.strip_prefix("origin/").unwrap_or(word).to_string())
    }

    fn base_file(repo: Option<&RepoName>) -> String {
        match repo {
            Some(repo) => format!("notes-{repo}.md"),
            None => "plan.md".into(),
        }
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

    pub(crate) fn open_one(conn: &Db, key: &str, repo: &str) -> Option<String> {
        Pr::by_ticket(conn)
            .get(key)?
            .iter()
            .find(|pr| (repo.is_empty() || pr.repo == repo) && pr.open())
            .map(Pr::key)
    }

    fn commit(
        &self,
        watched: &settings::Repo,
        folder: &Path,
        branch: &str,
        base: &str,
        base_file: &str,
        message: &Path,
    ) -> Result<(), FirstPrError> {
        let git = self.git.ok_or(GitError::NoGit)?;
        git.fetch_prune(folder)?;
        let target = format!("origin/{base}");
        let to = git.resolve(folder, &target).ok_or_else(|| {
            FirstPrError::Refused(format!(
                "the base {base} is not on origin. Change {base_file}'s `Base:` line to main and say the word again."
            ))
        })?;
        if base != git.default_branch(folder)
            && self
                .branches
                .ok_or(HostError::NoProgram)?
                .base_merged(watched, base)?
        {
            return Err(FirstPrError::Refused(format!(
                "the base {base} has a merged PR. Change {base_file}'s `Base:` line to main and say the word again."
            )));
        }
        let staged = git.staged(folder);
        let ahead = git.count(folder, &target, "HEAD").unwrap_or(0);
        if !staged && ahead == 0 {
            return Err(FirstPrError::Refused(format!(
                "nothing is staged in {}: `git add` the change first",
                folder.display()
            )));
        }
        if git.current_branch(folder).as_deref() != Some(branch) {
            let head = git.head(folder)?;
            let carry = staged && head != to;
            if carry {
                git.stash_tracked(folder)?;
            }
            git.checkout_branch(folder, branch, &target)?;
            if carry {
                git.stash_pop_index(folder).map_err(|why| {
                    FirstPrError::Refused(format!(
                        "the staged change does not fit on {base}: {}",
                        said(why)
                    ))
                })?;
            }
        }
        if staged {
            git.commit_file(folder, message)?;
        }
        Ok(())
    }

    fn create(
        &self,
        watched: &settings::Repo,
        branch: &str,
        base: &str,
        title: &str,
        body: &Path,
    ) -> Result<String, FirstPrError> {
        let wrote = self
            .branches
            .ok_or(HostError::NoProgram)?
            .create_pr(watched, branch, base, title, body, true);
        let again = matches!(wrote, Wrote::Unsure(_) | Wrote::Unreached(_));
        wrote.landed().map_err(|why| {
            if again {
                FirstPrError::TryAgain(why)
            } else {
                FirstPrError::Github(why)
            }
        })
    }

    fn listed(
        &self,
        watched: &settings::Repo,
        branch: &str,
    ) -> Result<Option<String>, FirstPrError> {
        Ok(self
            .branches
            .ok_or(HostError::NoProgram)?
            .open_pr_on(watched, branch)?)
    }

    fn keep_opened(
        conn: &mut Db,
        repo: &str,
        address: &str,
        ticket: &TicketKey,
        now: i64,
        drafted: bool,
    ) -> Result<(), Error> {
        if let Some((_, number)) = settings::Repo::pull_of(address) {
            let key = repo
                .parse()
                .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number))
                .to_string();
            Picture::opened(conn, &key, ticket, now, drafted)?;
        }
        Ok(())
    }

    fn pushed(
        &self,
        watched: &settings::Repo,
        folder: &Path,
        named: Option<String>,
        base_file: &str,
        branch: &str,
        message: &Path,
    ) -> Result<String, FirstPrError> {
        let git = self.git.ok_or(GitError::NoGit)?;
        let base = named.unwrap_or_else(|| git.default_branch(folder));
        self.commit(watched, folder, branch, &base, base_file, message)?;
        git.push_branch(folder, branch).map_err(|why| {
            FirstPrError::Refused(format!(
                "the push of {branch} failed, say the word again: {}",
                said(why)
            ))
        })?;
        Ok(base)
    }

    pub fn open(
        &self,
        state_dir: &StateDir,
        reg: &Registry,
        conn: &mut Db,
        key: &str,
        session: &str,
        now: i64,
    ) -> Result<String, Error> {
        let (ticket_key, repo_part) =
            TicketKey::parse_unit(key).map_err(|_| Error::NoJiraKey(key.to_string()))?;
        let part = repo_part.is_some();
        let ticket = ticket_key.as_str();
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
                        "{key} is in {}: say `ticket-workflow step {key} test` first",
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
        let watched = here
            .repo
            .parse()
            .ok()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .ok_or_else(|| InstructionsError::NotYourRepo(here.repo.clone()))?;
        if step.as_deref() == Some("pr") {
            if let Some(url) = self.listed(&watched, here.branch_or(ticket))? {
                Self::keep_opened(conn, &here.repo, &url, &ticket_key, now, false)?;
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
        let base = self.pushed(
            &watched,
            &folder,
            Self::base_named(state_dir, key),
            &Self::base_file(repo_part.as_ref()),
            branch,
            &message,
        )?;
        let address = self.create(
            &watched,
            branch,
            &base,
            &Self::titled(ticket, self.title),
            &body,
        )?;
        Self::keep_opened(conn, &here.repo, &address, &ticket_key, now, true)?;
        if let Some(git) = self.git {
            git.detach(&folder, "HEAD").or_log("detach head");
        }
        if !part && step.as_deref() != Some("pr") {
            Words { session, key }.reached(reg, conn, "pr", now)?;
        }
        log::action(&format!("tickets: {key}: PR opened {address}"));
        Ok(format!("{key}: PR opened {address}"))
    }
}

#[cfg(test)]
#[path = "tests/firstpr.rs"]
mod tests;
