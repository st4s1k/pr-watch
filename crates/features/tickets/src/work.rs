use crate::read::Read;
use crate::{InstructionsError, WorkError};
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use std::fmt::Write as _;
use std::path::Path;

use prw_core::jira::adf;
use prw_core::session::Kind;
use prw_core::{GitError, HostError};
use prw_jira::Filing;
use prw_sessions::launch::{self, Launcher};
use prw_sessions::options::{Job, Pass};
use prw_store::store::{AsRx, Db};
use prw_store::{checkouts, keep};
use prw_types::outside::Outside;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::pick::RepoPick;
use crate::prs::Pr;
use crate::read;
use crate::steps::Steps;
use crate::takenup::TakenUp;
use crate::ticket::Ticket;

const NOTE: &str = "ticket-work";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub repo: String,
    pub folder: String,
    pub branch: String,
}

impl Work {
    pub fn of(conn: &impl AsRx, key: &str) -> Option<Work> {
        Self::read(&keep::Keep::on(conn).note_get(NOTE, key).ok().flatten()?)
    }

    pub(crate) fn any_in(conn: &impl AsRx, folder: &Path) -> Result<bool, WorkError> {
        let kept = keep::Keep::on(conn).notes(NOTE)?;
        Ok(kept
            .iter()
            .filter_map(|(_, note)| Self::read(note))
            .any(|work| Path::new(&work.folder) == folder))
    }

    fn read(note: &str) -> Option<Work> {
        let kept: Value = serde_json::from_str(note).ok()?;
        Some(Work {
            repo: kept["repo"].as_str()?.into(),
            folder: kept["folder"].as_str()?.into(),
            branch: kept["branch"].as_str().unwrap_or("").into(),
        })
    }

    pub fn branch_or<'a>(&'a self, key: &'a str) -> &'a str {
        if self.branch.is_empty() {
            key
        } else {
            &self.branch
        }
    }

    pub fn keep(&self, conn: &mut Db, key: &str) -> Result<(), WorkError> {
        keep::Keep::on(conn)
            .note_put(
                NOTE,
                key,
                &json!({"repo": self.repo, "folder": self.folder, "branch": self.branch})
                    .to_string(),
            )
            .map_err(WorkError::from)
    }

    pub fn checkout<'a>(
        state_dir: &'a StateDir,
        conn: &impl AsRx,
        git: Option<&'a dyn Git>,
        branches: Option<&'a dyn GitHost>,
        repo: &str,
        key: &str,
    ) -> Result<Option<TakenUp<'a>>, WorkError> {
        if repo.is_empty() {
            return Ok(None);
        }
        let watched = repo
            .parse()
            .ok()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .ok_or_else(|| InstructionsError::NotYourRepo(repo.to_string()))?;
        let git = git.ok_or(GitError::NoGit)?;
        let branches = branches.ok_or(HostError::NoProgram)?;
        let (ticket, _) =
            TicketKey::parse_unit(key).map_err(|err| WorkError::Stored(err.to_string()))?;
        let turn = checkouts::Checkouts::new(state_dir, git, branches).turn(&watched)?;
        TakenUp::of(conn, turn, &ticket).map(Some)
    }

    fn folder_stands(&self, state_dir: &StateDir) -> Result<bool, WorkError> {
        let Ok(repo) = self.repo.parse() else {
            return Ok(false);
        };
        let folder = Path::new(&self.folder);
        Ok(!self.folder.is_empty() && checkouts::Checkouts::stands(state_dir, &repo, folder)?)
    }

    pub(crate) fn ensure_folder(
        &mut self,
        state_dir: &StateDir,
        conn: &impl AsRx,
        git: Option<&dyn Git>,
        branches: Option<&dyn GitHost>,
        key: &str,
    ) -> Result<bool, WorkError> {
        if self.repo.is_empty() || self.folder_stands(state_dir)? {
            return Ok(false);
        }
        self.folder = Self::checkout(state_dir, conn, git, branches, &self.repo, key)?
            .map_or_else(String::new, |taken| taken.folder);
        Ok(!self.folder.is_empty())
    }

    fn parent_repos(
        state_dir: &StateDir,
        conn: &Db,
        reads: Option<&dyn GitHost>,
        parent: &str,
        siblings: &[&str],
    ) -> Option<Vec<String>> {
        let by_ticket = Pr::by_ticket(conn);
        let prs = std::iter::once(parent)
            .chain(siblings.iter().copied())
            .filter_map(|key| by_ticket.get(key))
            .flatten();
        Pr::repos_of(prs, |pr| pr.changes_code(state_dir, reads))
    }

    pub fn pick_repo(
        state_dir: &StateDir,
        conn: &Db,
        branches: Option<&dyn GitHost>,
        reads: Option<&dyn GitHost>,
        row: &Value,
    ) -> String {
        let watched = Settings::of(state_dir).watched();
        let names: Vec<&str> = watched.iter().map(|repo| repo.name.as_str()).collect();
        let text = adf::plain(&row["descriptionDoc"]);
        let title = row["title"].as_str().unwrap_or("");
        let own = RepoPick::own_text(title, &texts(&row["components"]), &text);
        let kept = Read::kept(conn);
        let rows = read::all(&kept);
        let story = story_text(&rows, row);
        let story_line = RepoPick::module_line(&story_description(&rows, row));
        let pick = RepoPick { names: &names };
        if let Some(named) = pick.by_line(&RepoPick::module_line(&text), &story_line) {
            return named.to_string();
        }
        let parent = parent_key(row);
        let siblings = sibling_keys(&rows, row);
        let Some(from_parent) = Work::parent_repos(state_dir, conn, reads, parent, &siblings)
        else {
            return String::new();
        };
        let from_parent: Vec<&str> = from_parent.iter().map(String::as_str).collect();
        let by_code = || RepoPick::by_code(branches, &watched, &format!("{title} {text}"));
        pick.repo(&own, &story, &from_parent)
            .map(String::from)
            .or_else(by_code)
            .or_else(|| (names.len() == 1).then(|| names[0].to_string()))
            .unwrap_or_default()
    }

    pub fn prepare(
        state_dir: &StateDir,
        conn: &Db,
        git: Option<&dyn Git>,
        branches: Option<&dyn GitHost>,
        reads: Option<&dyn GitHost>,
        row: &Value,
    ) -> Result<Work, WorkError> {
        let key = row["key"].as_str().unwrap_or("");
        let picked = Work::pick_repo(state_dir, conn, branches, reads, row);
        let taken = Work::checkout(state_dir, conn, git, branches, &picked, key)?;
        Ok(Work {
            repo: picked,
            folder: taken.map_or_else(String::new, |taken| taken.folder),
            branch: String::new(),
        })
    }

    fn brief(&self, row: &Value, state_dir: &StateDir, conn: &Db, at_plan: bool) -> String {
        let (key, title) = (
            row["key"].as_str().unwrap_or(""),
            row["title"].as_str().unwrap_or(""),
        );
        let mut text = format!(
            "Ticket {key}: {}\n{}\n",
            Outside::wrap("Jira title", None, title),
            row["url"].as_str().unwrap_or("")
        );
        if self.repo.is_empty() {
            text.push_str(
                "No repo is picked yet: name the one it belongs to with `ticket-workflow repo`.\n",
            );
        } else {
            let _ = writeln!(text, "Repo: {} (your folder: {})", self.repo, self.folder);
        }
        let work_dir = TicketKey::parse_unit(key).map_or_else(
            |_| {
                state_dir
                    .join("tickets")
                    .join(key.replace(['/', '\\'], "_"))
            },
            |(ticket, _)| state_dir.ticket_work(&ticket),
        );
        let _ = writeln!(text, "The ticket's folder ($WORK): {}", work_dir.display());
        if at_plan {
            let _ = writeln!(text, "{key} is already at Planning: skip `ticket-workflow step {key} read` (it is refused), start at the survey."
            );
        }
        if !self.branch.is_empty() {
            let _ = writeln!(text, "Jira reopened {key} after its PR merged. Your PR goes on {}. Read its newest Jira comments first; any change a comment asks for follows the Jira-comment scope rule (only inside this ticket's scope; outside or unsure, ask with `ticket-workflow ask {key}`).",
                self.branch
            );
        }
        if Ticket::finishes(state_dir) {
            text.push_str("Finish in Jira: on.\n");
        }
        if let Some(told) = Steps::of(state_dir, conn, key).told() {
            let _ = writeln!(text, "{told}");
        }
        text
    }

    pub fn launch_plan(
        &self,
        launcher: &Launcher<'_>,
        state_dir: &StateDir,
        conn: &Db,
        row: &Value,
        at_plan: bool,
    ) -> Result<String, WorkError> {
        let key = row["key"].as_str().unwrap_or("");
        Ok(started(
            self.launch_plan_started(launcher, state_dir, conn, row, at_plan)?,
            key,
        ))
    }

    pub(crate) fn launch_plan_started(
        &self,
        launcher: &Launcher<'_>,
        state_dir: &StateDir,
        conn: &Db,
        row: &Value,
        at_plan: bool,
    ) -> Result<launch::Started, WorkError> {
        let key = row["key"].as_str().unwrap_or("");
        let (ticket, _) =
            TicketKey::parse_unit(key).map_err(|err| WorkError::Stored(err.to_string()))?;
        let folder = state_dir.ticket_work(&ticket);
        std::fs::create_dir_all(&folder).map_err(|why| WorkError::NotMade {
            folder: folder.clone(),
            why,
        })?;
        let input = self.brief(row, state_dir, conn, at_plan);
        let job = Job {
            kind: Kind::Plan,
            repo: &self.repo,
            pr: "",
            ticket: key,
            folder: Some(self.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(Into::into),
            input: &input,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        Ok(launcher.start(&job)?)
    }

    pub(crate) fn launch_build(
        &self,
        launcher: &Launcher<'_>,
        key: &str,
        input: &str,
    ) -> Result<launch::Started, WorkError> {
        let job = Job {
            kind: Kind::Build,
            repo: &self.repo,
            pr: "",
            ticket: key,
            folder: Some(self.folder.clone())
                .filter(|folder| !folder.is_empty())
                .map(Into::into),
            input,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        Ok(launcher.start(&job)?)
    }

    pub fn launch_local(
        &self,
        launcher: &Launcher<'_>,
        state_dir: &StateDir,
        row: &Value,
        hand: &str,
        merged: &[String],
    ) -> Result<String, WorkError> {
        let key = row["key"].as_str().unwrap_or("");
        let (ticket, _) =
            TicketKey::parse_unit(key).map_err(|err| WorkError::Stored(err.to_string()))?;
        let work = state_dir.ticket_work(&ticket);
        std::fs::create_dir_all(&work).map_err(|why| WorkError::NotMade {
            folder: work.clone(),
            why,
        })?;
        let root = Some(parent_key(row))
            .filter(|one| !one.is_empty())
            .unwrap_or(key);
        let folder = Filing::of(state_dir)
            .ok()
            .and_then(|filing| filing.existing(root))
            .unwrap_or_else(|| work.clone());
        let input = Self::local_brief(row, hand, merged, &folder, &work);
        let job = Job {
            kind: Kind::Local,
            repo: &self.repo,
            pr: "",
            ticket: key,
            folder: Some(folder),
            input: &input,
            short: false,
            pass: Pass::Full,
            model: None,
        };
        Ok(started(launcher.start(&job)?, key))
    }

    fn local_brief(
        row: &Value,
        hand: &str,
        merged: &[String],
        folder: &Path,
        work: &Path,
    ) -> String {
        let (key, title) = (
            row["key"].as_str().unwrap_or(""),
            row["title"].as_str().unwrap_or(""),
        );
        let mut text = format!(
            "Ticket {key}: {}\n{}\n",
            Outside::wrap("Jira title", None, title),
            row["url"].as_str().unwrap_or("")
        );
        let merged = if merged.is_empty() {
            "none".to_string()
        } else {
            merged.join(", ")
        };
        let _ = writeln!(text, "Merged PRs: {merged}");
        let _ = writeln!(text, "By hand: {hand}");
        let _ = writeln!(
            text,
            "The ticket's folder (its WORK.md): {}",
            folder.display()
        );
        let _ = writeln!(text, "Your notes folder ($WORK): {}", work.display());
        let _ = writeln!(
            text,
            "Do each part you can on this Mac, as the prw-local-work skill says."
        );
        let _ = writeln!(
            text,
            "Append your record to a `## Local work {key} <date>` section of WORK.md in the ticket's folder, and post the same text with `ticket-workflow jira comment {key} <file>`."
        );
        let _ = writeln!(
            text,
            "Write `$WORK/local.json` as {{\"parts\": [{{\"part\": \"<what>\", \"result\": \"pass|fail|yours\", \"why\": \"<one line>\"}}]}}, then run `ticket-workflow step {key} worked`."
        );
        text
    }
}

pub(crate) fn started(started: launch::Started, key: &str) -> String {
    match started {
        launch::Started::Started(id) => format!("{key}: started, session {id}"),
        launch::Started::Has(id) => format!("{key}: session {id} already runs"),
    }
}

fn sibling_keys<'a>(rows: &[&'a Value], row: &Value) -> Vec<&'a str> {
    let parent = parent_key(row);
    rows.iter()
        .filter(|one| !parent.is_empty() && parent_key(one) == parent && one["key"] != row["key"])
        .filter_map(|one| one["key"].as_str())
        .collect()
}

fn story_description(rows: &[&Value], row: &Value) -> String {
    let parent = parent_key(row);
    rows.iter()
        .find(|one| !parent.is_empty() && one["key"] == parent)
        .map(|story| adf::plain(&story["descriptionDoc"]))
        .unwrap_or_default()
}

fn story_text(rows: &[&Value], row: &Value) -> String {
    let parent = parent_key(row);
    rows.iter()
        .find(|one| !parent.is_empty() && one["key"] == parent)
        .map(|story| {
            RepoPick::own_text(
                story["title"].as_str().unwrap_or(""),
                &texts(&story["components"]),
                &adf::plain(&story["descriptionDoc"]),
            )
        })
        .unwrap_or_default()
}

fn texts(list: &Value) -> Vec<&str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn parent_key(row: &Value) -> &str {
    row["parent"]["key"].as_str().unwrap_or("")
}

#[cfg(test)]
#[path = "tests/work.rs"]
mod tests;
