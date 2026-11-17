//! Where a ticket works: the repo picked for it and the checkout made, kept under its key. The plan session starts
//! there (`ticket.rs` holds the clicks that start, stop and resume it), and Build it puts the folder on the plan's base.
use crate::read::Read;
use crate::{InstructionsError, WorkError};
use prw_core::config::Settings;
use std::path::Path;

use prw_core::git::Git;
use prw_core::jira::adf;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::{checkouts, keep, log};
use prw_sessions::launch::{self, Launcher};
use prw_sessions::options::Job;
use serde_json::{json, Value};

use crate::pick::RepoPick;
use crate::prs::Pr;
use crate::read;
use crate::startfiles::StartFiles;
use crate::ticket::Ticket;

const NOTE: &str = "ticket-work";

/// Where a ticket works: the watched repo's name (empty until one is picked) and its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub repo: String,
    pub folder: String,
}

impl Work {
    /// Where `key` works, none until a start kept it.
    pub fn of(conn: &Connection, key: &str) -> Option<Work> {
        let kept: Value =
            serde_json::from_str(&keep::note_get(conn, NOTE, key).ok().flatten()?).ok()?;
        Some(Work {
            repo: kept["repo"].as_str()?.into(),
            folder: kept["folder"].as_str()?.into(),
        })
    }

    pub fn keep(&self, conn: &mut Connection, key: &str) -> Result<(), WorkError> {
        keep::note_put(
            conn,
            NOTE,
            key,
            &json!({"repo": self.repo, "folder": self.folder}).to_string(),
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
        let folder = checkouts::for_ticket(&git, state_dir, &watched, key)?;
        Ok(Some(folder.display().to_string()))
    }

    /// The repos of the parent's merged PRs that changed code (a docs-only PR says nothing of where the work is).
    fn parent_repos(state_dir: &StateDir, conn: &Connection, parent: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for pr in Pr::by_ticket(conn).get(parent).into_iter().flatten() {
            if pr.merged && !found.contains(&pr.repo) && pr.changes_code(state_dir) {
                found.push(pr.repo.clone());
            }
        }
        found
    }

    /// The watched repo `row` belongs to, "" for none: the words of the ticket, its story and its parent's PRs name it,
    /// then the code its words name, then a lone watched repo.
    pub fn pick_repo(state_dir: &StateDir, conn: &Connection, row: &Value) -> String {
        let watched = Settings::of(state_dir).watched();
        let names: Vec<&str> = watched.iter().map(|repo| repo.name.as_str()).collect();
        let text = adf::plain(&row["descriptionDoc"]);
        let title = row["title"].as_str().unwrap_or("");
        let own = RepoPick::own_text(title, &texts(&row["components"]), &text);
        let story = story_text(&read::all(&Read::kept(conn)), row);
        let parent = row["parent"]["key"].as_str().unwrap_or("");
        let from_parent = Work::parent_repos(state_dir, conn, parent);
        let from_parent: Vec<&str> = from_parent.iter().map(String::as_str).collect();
        let by_code = || RepoPick::by_code(&watched, &format!("{title} {text}"));
        RepoPick { names: &names }
            .repo(&own, &story, &from_parent)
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

    /// Build it puts the ticket's folder on the plan's base (`Base: API-5443`): the session's tests need the base
    /// PR's code, and its own `git checkout` is refused. Only a folder with no tracked change moves (untracked files
    /// stay). The session still starts when the move fails; `prw pr-staged` says so again.
    pub fn on_base(&self, base: &str, key: &str) {
        if self.folder.is_empty() {
            return;
        }
        let folder = Path::new(&self.folder);
        let target = format!("origin/{base}");
        let moved = Git::find().map_err(WorkError::from).and_then(|git| {
            let run = |args: &[&str]| git.run(folder, args).map_err(WorkError::from);
            run(&["fetch", "--quiet", "origin"])?;
            run(&["rev-parse", "--verify", "--quiet", &target])?;
            if !run(&["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
                return Ok(());
            }
            run(&["checkout", "--quiet", "--detach", &target]).map(drop)
        });
        if let Err(why) = moved {
            log::action(&format!(
                "tickets: {key}: folder not put on {target}: {why}"
            ));
        }
    }
}

fn started(started: launch::Started, key: &str) -> String {
    match started {
        launch::Started::Started(id) => format!("{key}: started, session {id}"),
        launch::Started::Has(id) => format!("{key}: session {id} already runs"),
    }
}

/// The words of the ticket's story for the pick: its title, components and "Deployable:" line, from its read row.
fn story_text(rows: &[&Value], row: &Value) -> String {
    let parent = row["parent"]["key"].as_str().unwrap_or("");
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
