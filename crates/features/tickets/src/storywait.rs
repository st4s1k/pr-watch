//! What holds a story's move at its last merge: a merged ticket of it still finishing (its session writes the QA note
//! then), or main's run of the last merge commit, still going or red. No run on main, or a PR read before the merge
//! commit was kept, holds nothing.
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::points::Points;
use crate::read;
use crate::step::Step;
use crate::ticket::Ticket;

pub(crate) enum Wait {
    /// A merged ticket of the story that is not over yet.
    Finishing(String),
    /// Main's run of the merge commit (its short sha) still goes: its earliest queued or running job.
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
    /// The run could not be read: why.
    Unread(String),
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

impl Wait {
    /// What holds the move of `key` (a story, or a lone ticket); None: nothing, it moves.
    pub(crate) fn of(
        state_dir: &StateDir,
        conn: &Connection,
        read: &Value,
        key: &str,
        now: i64,
    ) -> Option<Wait> {
        let mut tickets: Vec<String> = read::all(read)
            .into_iter()
            .filter(|row| prw_core::claimed::story_in(row) == Some(key))
            .filter_map(|row| row["key"].as_str().map(String::from))
            .collect();
        if tickets.is_empty() {
            tickets.push(key.to_string());
        }
        let merged: Vec<_> = Points::pictures(conn)
            .into_iter()
            .filter(|one| one.mine && one.merged && tickets.contains(&one.ticket))
            .collect();
        // a merged Pr step moves to Finishing later in the same check
        if let Some(open) = tickets.iter().find(|ticket| {
            merged.iter().any(|one| &one.ticket == *ticket)
                && matches!(
                    Ticket::of(conn, ticket).step(),
                    Some(Step::Pr | Step::Finishing)
                )
        }) {
            return Some(Wait::Finishing(open.clone()));
        }
        let last = merged.iter().max_by_key(|one| one.merged_at.as_str())?;
        let commit = Some(last.merge_commit.as_str()).filter(|sha| !sha.is_empty())?;
        let repo = last
            .key
            .parse::<PrKey>()
            .ok()
            .and_then(|pr| Settings::of(state_dir).repo(pr.repo()))?;
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => return Some(Wait::Unread(why.to_string())),
        };
        let run = prw_pr::mainred::run_of(&github, &repo, commit, &clock::stamp(now));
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

    /// The row's words and their link ("" for none).
    pub(crate) fn said(&self, now: i64) -> (String, String) {
        match self {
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
