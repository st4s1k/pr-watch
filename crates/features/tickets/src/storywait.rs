use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::HostError;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::points::Points;
use crate::read;
use crate::step::Step;
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;

pub(crate) enum Wait {
    Teammate(TeammateWait),
    Finishing(String),
    Running {
        sha: String,
        name: String,
        status: String,
        url: String,
        started: String,
    },
    Red {
        name: String,
        url: String,
        sha: String,
    },
    Unread(String),
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

impl Wait {
    pub(crate) fn of(
        state_dir: &StateDir,
        conn: &Db,
        reads: Option<&dyn GitHost>,
        read: &Value,
        key: &str,
        now: i64,
    ) -> Option<Wait> {
        let rows = read::all(read);
        if let Some(wait) = TeammateWait::in_rows(&rows, key) {
            return Some(Wait::Teammate(wait));
        }
        Self::own_of(state_dir, conn, reads, &rows, key, now)
    }

    pub(crate) fn own_of(
        state_dir: &StateDir,
        conn: &Db,
        reads: Option<&dyn GitHost>,
        rows: &[&Value],
        key: &str,
        now: i64,
    ) -> Option<Wait> {
        let mut tickets: Vec<String> = rows
            .iter()
            .filter(|row| prw_store::claimed::story_in(row) == Some(key))
            .filter_map(|row| row["key"].as_str().map(String::from))
            .collect();
        if tickets.is_empty() {
            tickets.push(key.to_string());
        }
        let merged: Vec<_> = Points::pictures(conn)
            .into_iter()
            .filter(|one| {
                one.mine
                    && one.merged
                    && one
                        .ticket
                        .as_ref()
                        .is_some_and(|t| tickets.iter().any(|k| k == t.as_str()))
            })
            .collect();
        if let Some(open) = tickets.iter().find(|ticket| {
            merged.iter().any(|one| {
                one.ticket
                    .as_ref()
                    .is_some_and(|t| t.as_str() == ticket.as_str())
            }) && matches!(
                Ticket::of(conn, ticket).step(),
                Some(Step::Pr | Step::Finishing | Step::Local)
            )
        }) {
            return Some(Wait::Finishing(open.clone()));
        }
        let last = merged.iter().max_by_key(|one| one.merged_at.as_str())?;
        let commit = last
            .merge_commit
            .as_ref()
            .map(prw_types::CommitSha::as_str)?;
        let repo = last
            .key
            .parse::<PrKey>()
            .ok()
            .and_then(|pr| pr.repo_name())
            .and_then(|name| Settings::of(state_dir).repo(&name))?;
        let Some(reads) = reads else {
            return Some(Wait::Unread(HostError::NoProgram.to_string()));
        };
        let run = prw_pr::mainred::run_of(reads, &repo, commit, &clock::stamp(now));
        let sha = short(commit).to_string();
        let state = run["state"].as_str();
        match state {
            Some("green" | "none") => None,
            Some("running") => {
                let job = &run["going"][0];
                Some(Wait::Running {
                    sha,
                    name: job["name"].as_str().unwrap_or("").into(),
                    status: job["status"].as_str().unwrap_or("").into(),
                    url: job["url"].as_str().unwrap_or("").into(),
                    started: job["started"].as_str().unwrap_or("").into(),
                })
            }
            Some("red") => Some(Wait::Red {
                name: run["failing"][0]["name"].as_str().unwrap_or("").into(),
                url: run["failing"][0]["url"].as_str().unwrap_or("").into(),
                sha,
            }),
            _ => Some(Wait::Unread(
                run["error"].as_str().unwrap_or("unknown").to_string(),
            )),
        }
    }

    pub(crate) fn said(&self, now: i64) -> (String, String) {
        match self {
            Wait::Teammate(wait) => (wait.text(), wait.url.clone()),
            Wait::Finishing(key) => (format!("Waits for {key} to finish."), String::new()),
            Wait::Running {
                sha,
                name,
                status,
                url,
                started,
            } => {
                if name.is_empty() {
                    return (format!("Waits for main's run of {sha}."), url.clone());
                }
                let doing = if status.eq_ignore_ascii_case("in_progress") {
                    "running"
                } else {
                    "queued"
                };
                let since = clock::parse(started)
                    .map(|at| format!(" since {}", clock::when(at, now)))
                    .unwrap_or_default();
                (
                    format!("Waits for main's run of {sha} · its {name} job {doing}{since}"),
                    url.clone(),
                )
            }
            Wait::Red { name, url, sha } => {
                (format!("Main's run {name} is red on {sha}."), url.clone())
            }
            Wait::Unread(why) => (
                format!("Main's run was not read: {why}; tried again at the next check"),
                String::new(),
            ),
        }
    }
}

#[cfg(test)]
#[path = "tests/storywait.rs"]
mod tests;
