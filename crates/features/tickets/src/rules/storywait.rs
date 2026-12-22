use serde_json::Value;

use super::mainrun::MainRun;

#[derive(Debug, PartialEq, Eq)]
pub enum RunStatus {
    GreenOrNone,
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

pub struct WaitCandidate<'a> {
    pub ticket: &'a str,
    pub has_merged: bool,
    pub is_finishing_step: bool,
}

pub struct WaitCheck;

impl WaitCheck {
    pub fn short(sha: &str) -> &str {
        &sha[..sha.len().min(7)]
    }

    pub fn finishing_ticket(candidates: &[WaitCandidate<'_>]) -> Option<String> {
        candidates
            .iter()
            .find(|one| one.has_merged && one.is_finishing_step)
            .map(|one| one.ticket.to_string())
    }

    pub fn known(commit: &str, note: Option<&Value>, main: MainRun) -> Option<RunStatus> {
        match main {
            MainRun::SameGreen | MainRun::LaterGreen => Some(RunStatus::GreenOrNone),
            MainRun::SameWaits => note
                .filter(|note| note["error"].is_null())
                .map(|note| Self::from_run(commit, note)),
            MainRun::NoFact => None,
        }
    }

    pub fn from_run(commit: &str, run: &Value) -> RunStatus {
        let sha = Self::short(commit).to_string();
        let state = run["state"].as_str();
        match state {
            Some("green" | "none") => RunStatus::GreenOrNone,
            Some("running") => {
                let job = &run["going"][0];
                RunStatus::Running {
                    sha,
                    name: job["name"].as_str().unwrap_or("").into(),
                    status: job["status"].as_str().unwrap_or("").into(),
                    url: job["url"].as_str().unwrap_or("").into(),
                    started: job["started"].as_str().unwrap_or("").into(),
                }
            }
            Some("red") => RunStatus::Red {
                name: run["failing"][0]["name"].as_str().unwrap_or("").into(),
                url: run["failing"][0]["url"].as_str().unwrap_or("").into(),
                sha,
            },
            _ => RunStatus::Unread(run["error"].as_str().unwrap_or("unknown").to_string()),
        }
    }

    pub fn said_finishing(key: &str) -> String {
        format!("Waits for {key} to finish.")
    }

    pub fn said_running(sha: &str, name: &str, status: &str, started_when: Option<&str>) -> String {
        if name.is_empty() {
            return format!("Waits for main's run of {sha}.");
        }
        let doing = if status.eq_ignore_ascii_case("in_progress") {
            "running"
        } else {
            "queued"
        };
        let since = started_when
            .map(|when| format!(" since {when}"))
            .unwrap_or_default();
        format!("Waits for main's run of {sha} · its {name} job {doing}{since}")
    }

    pub fn said_red(name: &str, sha: &str) -> String {
        format!("Main's run {name} is red on {sha}.")
    }

    pub fn said_unread(why: &str) -> String {
        format!("Main's run was not read: {why}; tried again at the next check")
    }
}

#[cfg(test)]
#[path = "tests/storywait.rs"]
mod tests;
