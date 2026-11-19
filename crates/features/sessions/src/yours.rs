//! The hook of a Claude you open yourself (`prw session-start`, at SessionStart and at each prompt): in a clone of a
//! watched repo, with "Show waiting PRs when you start Claude" on, it tells what waits for you, and once per head the
//! open findings of the PR on the folder's branch; anywhere else it prints nothing. A session PR Watch started needs
//! none of it.
use prw_core::config::Settings;
use std::process::Command;

use prw_core::statedir::StateDir;
use prw_core::{keep, settings, store};
use serde_json::Value;

use crate::pulled::Pulled;

/// An open PR as the hook reads it: a plain value the hook's parent makes of the card PR Watch keeps of it.
pub struct OpenPr {
    pub key: String,
    pub repo: String,
    pub number: u64,
    pub title: String,
    /// Its state as the card says it.
    pub word: String,
    /// The owner as the table says it (`you`: it waits for you).
    pub owner: String,
    pub branch: String,
    pub head: String,
    /// You are its author.
    pub mine: bool,
    /// The ids of the private review's findings still open.
    pub findings: Vec<String>,
}

/// The hook of a Claude you open yourself, under one state folder.
pub struct Yours<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Yours<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// `(host, owner/name)` of a git remote, lower case: `https://host/owner/name.git`, `ssh://git@host:22/owner/name`
    /// and `git@host:owner/name.git` all give the same.
    fn address(url: &str) -> Option<(String, String)> {
        let url = url.trim().trim_end_matches('/');
        let url = url.strip_suffix(".git").unwrap_or(url);
        let (host, path) = match url.split_once("://") {
            Some((_, rest)) => rest
                .rsplit_once('@')
                .map_or(rest, |(_, rest)| rest)
                .split_once('/')?,
            None => url
                .rsplit_once('@')
                .map_or(url, |(_, rest)| rest)
                .split_once(':')?,
        };
        let host = host.split(':').next().unwrap_or(host);
        Some((
            host.to_lowercase(),
            path.trim_start_matches('/').to_lowercase(),
        ))
    }

    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    pub(crate) fn git(folder: &str, args: &[&str]) -> String {
        Command::new("git")
            .args(["-C", folder])
            .args(args)
            .output()
            .map(|run| String::from_utf8_lossy(&run.stdout).trim().to_string())
            .unwrap_or_default()
    }

    /// The watched repo whose clone `folder` is in: its origin names the repo.
    pub(crate) fn repo_of(&self, folder: &str) -> Option<settings::Repo> {
        let here = Self::address(&Self::git(folder, &["remote", "get-url", "origin"]))?;
        Settings::of(self.state_dir)
            .watched()
            .into_iter()
            .find(|repo| {
                let host = if repo.host.is_empty() {
                    "github.com"
                } else {
                    &repo.host
                };
                (host.to_lowercase(), repo.repo.to_lowercase()) == here
            })
    }

    /// What waits for you in `repo`.
    fn waiting(prs: &[OpenPr], repo: &settings::Repo) -> String {
        let mine: Vec<String> = prs
            .iter()
            .filter(|pr| pr.repo == repo.name && pr.owner == "you")
            .map(|pr| format!("  {} {} · {}\n", pr.key, pr.title, pr.word))
            .collect();
        match mine.len() {
            0 => String::new(),
            count => format!(
                "PR Watch: {count} PR(s) of {} wait for you:\n{}",
                repo.repo,
                mine.concat()
            ),
        }
    }

    /// The open findings of the PR on this folder's branch, said once per head to each session.
    fn findings(
        &self,
        conn: &mut store::Connection,
        prs: &[OpenPr],
        repo: &settings::Repo,
        folder: &str,
        session: &str,
    ) -> String {
        if Settings::of(self.state_dir).setting("auto_fix")["on"].as_bool() == Some(false) {
            return String::new();
        }
        let branch = Self::git(folder, &["symbolic-ref", "--short", "-q", "HEAD"]);
        let Some(pr) = prs.iter().find(|pr| {
            pr.repo == repo.name && pr.mine && !branch.is_empty() && pr.branch == branch
        }) else {
            return String::new();
        };
        let told = format!("told:{session}:{}@{}", pr.key, pr.head);
        let heard = keep::Keep::on(conn)
            .serve_get(&told)
            .ok()
            .flatten()
            .is_some();
        if pr.findings.is_empty() || heard || keep::Keep::on(conn).serve_put(&told, "1").is_err() {
            return String::new();
        }
        format!(
            "PR Watch: {} ({}) has {} open finding(s) from the private review: {}. PR Watch's fix session works on them.\n",
            pr.key,
            pr.title,
            pr.findings.len(),
            pr.findings.join(", ")
        )
    }

    /// What the hook prints for the hook's JSON `input`; nothing when the folder is not a clone of a watched repo. `open`
    /// reads the open PRs for it, asked only in such a clone.
    pub fn hook(
        &self,
        input: &str,
        open: impl FnOnce(&store::Connection) -> Option<Vec<OpenPr>>,
    ) -> String {
        let state_dir = self.state_dir;
        let hook: Value = serde_json::from_str(input).unwrap_or_default();
        let folder = hook["cwd"].as_str().map_or_else(
            || {
                std::env::current_dir()
                    .map(|dir| dir.display().to_string())
                    .unwrap_or_default()
            },
            String::from,
        );
        let session = hook["session_id"].as_str().unwrap_or("none");
        let on = Settings::of(state_dir).setting("session_list");
        if std::env::var_os("PR_WATCH_BACKGROUND").is_some() || on.as_bool() != Some(true) {
            return String::new();
        }
        let Some(repo) = self.repo_of(&folder) else {
            return String::new();
        };
        let Ok(mut conn) = store::open(&state_dir.db()) else {
            return String::new();
        };
        let Some(prs) = open(&conn) else {
            return String::new();
        };
        let start = hook["hook_event_name"] != "UserPromptSubmit";
        let list = if start {
            Self::waiting(&prs, &repo)
        } else {
            String::new()
        };
        list + &self.findings(&mut conn, &prs, &repo, &folder, session)
            + &Pulled {
                folder: &folder,
                session,
            }
            .note(&mut conn, &prs)
    }
}
