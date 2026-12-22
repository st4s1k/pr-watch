use crate::{Error, FirstPrError, InstructionsError};
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use std::path::{Path, PathBuf};

use prw_core::git::{said, Failed, Git};
use prw_core::githost::Wrote;
use prw_core::log::OrLog;
use prw_core::{log, GitError, HostError};
use prw_pr::picture::Picture;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::{settings, TicketKey};

use crate::onbase::{Holds, Try};
use crate::prs::Pr;
use crate::rules::firstpr::FirstPrPlan;
use crate::ticket::Ticket;
use crate::words::Words;
use crate::work::Work;
use prw_pr::opening::Opening;

pub struct FirstPr<'a> {
    pub title: &'a str,
    pub message_file: &'a str,
    pub body_file: &'a str,
    pub git: Option<&'a dyn Git>,
    pub branches: Option<&'a dyn GitHost>,
}

struct Landing<'a> {
    watched: &'a settings::Repo,
    folder: &'a Path,
    branch: &'a str,
    base_file: &'a str,
    message: &'a Path,
    merged: Option<String>,
}

impl Landing<'_> {
    fn delivered_tip(&self, git: &dyn Git) -> Option<String> {
        let merged = self.merged.as_deref()?;
        git.resolve(self.folder, &format!("refs/heads/{merged}"))
            .map(|sha| sha.to_string())
    }
}

impl FirstPr<'_> {
    pub(crate) fn base_named(state_dir: &StateDir, key: &str) -> Option<String> {
        let (ticket, repo) = TicketKey::parse_unit(key).ok()?;
        let plan = std::fs::read_to_string(
            state_dir
                .ticket_work(&ticket)
                .join(FirstPrPlan::base_file(repo.as_ref())),
        )
        .ok()?;
        FirstPrPlan::parse_base(&plan)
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

    fn holds_only_a_replaced_base_tip(
        git: &dyn Git,
        folder: &Path,
        target: &str,
    ) -> Result<bool, Failed> {
        let on_one_line =
            git.is_ancestor(folder, target, "HEAD") || git.is_ancestor(folder, "HEAD", target);
        if on_one_line {
            return Ok(false);
        }
        Ok(git.fork_point(folder, target)? == Some(git.head(folder)?))
    }

    fn commit(&self, landing: &Landing, base: &str) -> Result<(), FirstPrError> {
        let Landing {
            watched,
            folder,
            branch,
            base_file,
            message,
            ..
        } = *landing;
        let git = self.git.ok_or(GitError::NoGit)?;
        git.fetch_prune(folder)?;
        let target = format!("origin/{base}");
        let base_on_origin = git.resolve(folder, &target).is_some();
        let base_is_default = base == git.default_branch(folder);
        let base_merged = if base_on_origin && !base_is_default {
            self.branches
                .ok_or(HostError::NoProgram)?
                .base_merged(watched, base)?
        } else {
            false
        };
        FirstPrPlan::check_base(
            base_on_origin,
            base_is_default,
            base_merged,
            base,
            base_file,
        )
        .map_err(|why| FirstPrError::Refused(why.message()))?;
        let staged = git.staged(folder)?;
        let current = git.current_branch(folder);
        let on_branch = current.as_deref() == Some(branch);
        if !on_branch {
            if current.is_some() {
                git.detach(folder, "HEAD")?;
            }
            let holds = if staged && Self::holds_only_a_replaced_base_tip(git, folder, &target)? {
                Holds::StagedFilesOnly
            } else {
                Holds::Commits {
                    delivered: landing.delivered_tip(git),
                }
            };
            Try {
                folder,
                git: self.git,
                target: &target,
                carry: true,
                holds,
            }
            .run()
            .map_err(|moved| FirstPrError::Refused(moved.why))?;
        }
        let count_ahead = if staged {
            0
        } else {
            git.count(folder, &target, "HEAD")?
        };
        FirstPrPlan::check_changes(staged, count_ahead, &folder.display().to_string())
            .map_err(|why| FirstPrError::Refused(why.message()))?;
        if !on_branch {
            git.checkout_branch(folder, branch, "HEAD")?;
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

    fn pushed(&self, landing: &Landing, named: Option<String>) -> Result<String, FirstPrError> {
        let git = self.git.ok_or(GitError::NoGit)?;
        let base = named.unwrap_or_else(|| git.default_branch(landing.folder));
        self.commit(landing, &base)?;
        git.push_branch(landing.folder, landing.branch)
            .map_err(|why| {
                FirstPrError::Refused(format!(
                    "the push of {} failed, say the word again: {}",
                    landing.branch,
                    said(why)
                ))
            })?;
        Ok(base)
    }

    fn inputs(
        &self,
        key: &str,
        part: bool,
        step: Option<&str>,
    ) -> Result<(PathBuf, PathBuf), Error> {
        FirstPrPlan::validate_inputs(key, part, step, self.title)
            .map_err(|why| Error::Refused(why.message()))?;
        Ok((
            Self::file(self.message_file, "the commit message")?,
            Self::file(self.body_file, "the description")?,
        ))
    }

    fn watched(state_dir: &StateDir, repo: &str) -> Result<settings::Repo, Error> {
        repo.parse()
            .ok()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .ok_or_else(|| InstructionsError::NotYourRepo(repo.to_string()).into())
    }

    fn found(
        &self,
        watched: &settings::Repo,
        repo: &str,
        branch: &str,
        open: Option<String>,
    ) -> Result<Option<Found>, FirstPrError> {
        Ok(match open {
            Some(pr) => Some(Found {
                pr: Some(pr.clone()),
                shown: pr,
            }),
            None => self.listed(watched, branch)?.map(|url| Found {
                pr: FirstPrPlan::pr_key(repo, &url),
                shown: url,
            }),
        })
    }

    fn created(
        &self,
        conn: &mut Db,
        unit: &Unit,
        watched: &settings::Repo,
        base: &str,
        body: &Path,
    ) -> Result<String, Error> {
        Opening::on(conn).keep(unit.key, unit.repo, unit.branch)?;
        let title = FirstPrPlan::titled(unit.ticket.as_str(), self.title);
        self.create(watched, unit.branch, base, &title, body)
            .inspect_err(|why| {
                if matches!(why, FirstPrError::Github(_)) {
                    Opening::on(conn)
                        .forget(unit.key)
                        .or_log("forget pr-opening");
                }
            })
            .map_err(Error::from)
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
        if let Some(reply) = FirstPrPlan::early_open_at_pr(
            key,
            part,
            step.as_deref(),
            Self::open_one(conn, ticket, "").as_deref(),
        ) {
            return Ok(reply);
        }
        let Some(here) = Work::of(conn, key).filter(|here| !here.repo.is_empty()) else {
            return Err(Error::Refused(format!(
                "{key} has no repo and no folder yet: nothing to open a PR from"
            )));
        };
        let branch = here.branch_or(ticket);
        let open = Self::open_one(conn, ticket, &here.repo);
        if let Some(pr) = &open {
            if FirstPrPlan::should_claim_open_pr(part, step.as_deref()) {
                if Opening::on(conn).claim(&here.repo, branch)? {
                    Picture::opened(conn, pr, &ticket_key, now, true)?;
                }
                return Ok(format!("{key}: {pr} is open, no second PR"));
            }
        }
        let (message, body) = self.inputs(key, part, step.as_deref())?;
        let watched = Self::watched(state_dir, &here.repo)?;
        let found = self.found(&watched, &here.repo, branch, open)?;
        let folder = PathBuf::from(&here.folder);
        let has_folder = folder.join(".git").exists();
        let base_file = FirstPrPlan::base_file(repo_part.as_ref());
        let landing = Landing {
            watched: &watched,
            folder: &folder,
            branch,
            base_file: &base_file,
            message: &message,
            merged: Some(&here.branch)
                .filter(|fix| !fix.is_empty())
                .and_then(|_| Pr::merged_branch(conn, ticket)),
        };
        let unit = Unit {
            key,
            ticket: &ticket_key,
            repo: &here.repo,
            branch,
            folder: &folder,
            step: step.as_deref(),
            part,
            session,
            now,
        };
        if let Some(found) = found {
            if has_folder {
                if let Some(git) = self.git {
                    if git.staged(&folder).map_err(FirstPrError::from)? {
                        self.pushed(&landing, Self::base_named(state_dir, key))?;
                    }
                }
            }
            unit.ended(self.git, reg, conn, found.pr.as_deref(), false)?;
            return Ok(format!("{key}: {} is open, no second PR", found.shown));
        }
        if !has_folder {
            return Err(Error::Refused(format!(
                "{} is no worktree of {}",
                folder.display(),
                here.repo
            )));
        }
        let base = self.pushed(&landing, Self::base_named(state_dir, key))?;
        let address = self.created(conn, &unit, &watched, &base, &body)?;
        unit.ended(
            self.git,
            reg,
            conn,
            FirstPrPlan::pr_key(&here.repo, &address).as_deref(),
            true,
        )?;
        log::action(&format!("tickets: {key}: PR opened {address}"));
        Ok(format!("{key}: PR opened {address}"))
    }
}

struct Found {
    pr: Option<String>,
    shown: String,
}

struct Unit<'a> {
    key: &'a str,
    ticket: &'a TicketKey,
    repo: &'a str,
    branch: &'a str,
    folder: &'a Path,
    step: Option<&'a str>,
    part: bool,
    session: &'a str,
    now: i64,
}

impl Unit<'_> {
    fn ended(
        &self,
        git: Option<&dyn Git>,
        reg: &Registry,
        conn: &mut Db,
        pr: Option<&str>,
        created: bool,
    ) -> Result<(), Error> {
        let claimed = Opening::on(conn).claim(self.repo, self.branch)?;
        if let Some(pr) = pr {
            Picture::opened(conn, pr, self.ticket, self.now, created || claimed)?;
        }
        if let Some(git) = git {
            git.detach(self.folder, "HEAD").or_log("detach head");
        }
        if FirstPrPlan::should_advance_pr(self.part, self.step) {
            Words {
                session: self.session,
                key: self.key,
            }
            .reached(reg, conn, "pr", self.now)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/firstpr.rs"]
mod tests;
