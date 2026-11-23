//! Where a ticket works: the repo picked for it and the checkout made, kept under its key. The plan session starts
//! there (`ticket.rs` holds the clicks that start, stop and resume it); `onbase.rs` keeps the folder on the plan's base.
use crate::read::Read;
use crate::{InstructionsError, WorkError};
use prw_core::config::Settings;

use prw_core::git::Git;
use prw_core::jira::adf;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{checkouts, keep};
use prw_sessions::launch::{self, Launcher};
use prw_sessions::options::Job;
use serde_json::{json, Value};

use crate::pick::RepoPick;
use crate::prs::Pr;
use crate::read;
use crate::startfiles::StartFiles;
use crate::ticket::Ticket;

const NOTE: &str = "ticket-work";

/// Where a ticket works: the watched repo's name (empty until one is picked), its folder and the branch its PR goes on
/// ("" means the ticket's key; a ticket Jira reopened after its PR merged has a `-fix` branch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub repo: String,
    pub folder: String,
    pub branch: String,
}

impl Work {
    /// Where `key` works, none until a start kept it.
    pub fn of(conn: &Connection, key: &str) -> Option<Work> {
        let kept: Value =
            serde_json::from_str(&keep::Keep::on(conn).note_get(NOTE, key).ok().flatten()?).ok()?;
        Some(Work {
            repo: kept["repo"].as_str()?.into(),
            folder: kept["folder"].as_str()?.into(),
            branch: kept["branch"].as_str().unwrap_or("").into(),
        })
    }

    /// The branch the ticket's PR goes on: the kept one, else its key.
    pub fn branch_or<'a>(&'a self, key: &'a str) -> &'a str {
        if self.branch.is_empty() {
            key
        } else {
            &self.branch
        }
    }

    pub fn keep(&self, conn: &mut Connection, key: &str) -> Result<(), WorkError> {
        keep::Keep::on(conn)
            .note_put(
                NOTE,
                key,
                &json!({"repo": self.repo, "folder": self.folder, "branch": self.branch})
                    .to_string(),
            )
            .map_err(WorkError::from)
    }

    /// The folder of `repo` for `key`, made: none (and no repo) when none is named.
    pub fn checkout(
        state_dir: &StateDir,
        repo: &str,
        key: &str,
    ) -> Result<Option<String>, WorkError> {
        if repo.is_empty() {
            return Ok(None);
        }
        let watched = Settings::of(state_dir)
            .repo(repo)
            .ok_or_else(|| InstructionsError::NotYourRepo(repo.to_string()))?;
        let git = Git::find()?;
        let folder = checkouts::Checkouts::new(state_dir).for_ticket(&git, &watched, key)?;
        Ok(Some(folder.display().to_string()))
    }

    /// The repos of the story's PRs and of its sibling subtasks' PRs: an open one counts, a merged one only when it
    /// changed code (a docs-only PR says nothing of where the work is).
    fn parent_repos(
        state_dir: &StateDir,
        conn: &Connection,
        parent: &str,
        siblings: &[&str],
    ) -> Vec<String> {
        let by_ticket = Pr::by_ticket(conn);
        let prs = std::iter::once(parent)
            .chain(siblings.iter().copied())
            .filter_map(|key| by_ticket.get(key))
            .flatten();
        Pr::repos_of(prs, |pr| pr.changes_code(state_dir))
    }

    /// The watched repo `row` belongs to, "" for none: the words of the ticket, its story and its parent's PRs name it,
    /// then the code its words name, then a lone watched repo.
    pub fn pick_repo(state_dir: &StateDir, conn: &Connection, row: &Value) -> String {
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
        let from_parent = Work::parent_repos(state_dir, conn, parent, &siblings);
        let from_parent: Vec<&str> = from_parent.iter().map(String::as_str).collect();
        let by_code = || RepoPick::by_code(&watched, &format!("{title} {text}"));
        pick.repo(&own, &story, &from_parent)
            .map(String::from)
            .or_else(by_code)
            .or_else(|| (names.len() == 1).then(|| names[0].to_string()))
            .unwrap_or_default()
    }

    /// The repo and checkout `row`'s plan works in: the repo picked, its folder made.
    pub fn prepare(
        state_dir: &StateDir,
        conn: &Connection,
        row: &Value,
    ) -> Result<Work, WorkError> {
        let key = row["key"].as_str().unwrap_or("");
        let picked = Work::pick_repo(state_dir, conn, row);
        let folder = Work::checkout(state_dir, &picked, key)?;
        Ok(Work {
            repo: picked,
            folder: folder.unwrap_or_default(),
            branch: String::new(),
        })
    }

    /// The text of the ticket's first prompt: what it is, where it works, and your instructions for that repo.
    fn brief(&self, row: &Value, state_dir: &StateDir, at_plan: bool, rules: &str) -> String {
        let (key, title) = (
            row["key"].as_str().unwrap_or(""),
            row["title"].as_str().unwrap_or(""),
        );
        let mut text = format!(
            "Ticket {key}: {title}\n{}\n",
            row["url"].as_str().unwrap_or("")
        );
        if self.repo.is_empty() {
            text.push_str("No repo is picked yet: name the one it belongs to with `prw repo`.\n");
        } else {
            text.push_str(&format!(
                "Repo: {} (your folder: {})\n",
                self.repo, self.folder
            ));
        }
        text.push_str(&format!(
            "The ticket's folder ($WORK): {}\n",
            state_dir.ticket_work(key).display()
        ));
        if at_plan {
            text.push_str(&format!(
                "{key} is already at Planning: skip `prw step {key} read` (it is refused), start at the survey.\n"
            ));
        }
        if !self.branch.is_empty() {
            text.push_str(&format!(
                "Jira reopened {key} after its PR merged. Your PR goes on {}. Read its newest Jira comments first.\n",
                self.branch
            ));
        }
        if Ticket::finishes(state_dir) {
            text.push_str("Finish in Jira: on.\n");
        }
        if !rules.is_empty() {
            text.push_str(rules);
            text.push('\n');
        }
        text
    }

    /// The plan session of `row`, launched in this folder with the ticket and your instructions for that repo.
    pub fn launch_plan(
        &self,
        state_dir: &StateDir,
        row: &Value,
        at_plan: bool,
    ) -> Result<String, WorkError> {
        let key = row["key"].as_str().unwrap_or("");
        let folder = state_dir.ticket_work(key);
        std::fs::create_dir_all(&folder).map_err(|why| WorkError::NotMade {
            folder: folder.to_path_buf(),
            why,
        })?;
        let rules = StartFiles {
            state_dir,
            repo: &self.repo,
        }
        .write(&folder)?;
        let input = self.brief(row, state_dir, at_plan, &rules);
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
        };
        Ok(started(Launcher::of(state_dir).start(&job)?, key))
    }
}

fn started(started: launch::Started, key: &str) -> String {
    match started {
        launch::Started::Started(id) => format!("{key}: started, session {id}"),
        launch::Started::Has(id) => format!("{key}: session {id} already runs"),
    }
}

/// The keys of the other subtasks of `row`'s story.
fn sibling_keys<'a>(rows: &[&'a Value], row: &Value) -> Vec<&'a str> {
    let parent = parent_key(row);
    rows.iter()
        .filter(|one| !parent.is_empty() && parent_key(one) == parent && one["key"] != row["key"])
        .filter_map(|one| one["key"].as_str())
        .collect()
}

/// The description of `row`'s story, as plain text ("" for none).
fn story_description(rows: &[&Value], row: &Value) -> String {
    let parent = parent_key(row);
    rows.iter()
        .find(|one| !parent.is_empty() && one["key"] == parent)
        .map(|story| adf::plain(&story["descriptionDoc"]))
        .unwrap_or_default()
}

/// The words of the ticket's story for the pick: its title, components and "Deployable:" line, from its read row.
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

/// The key of the ticket's parent as Jira gives it, "" for none.
fn parent_key(row: &Value) -> &str {
    row["parent"]["key"].as_str().unwrap_or("")
}
