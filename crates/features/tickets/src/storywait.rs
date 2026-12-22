use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::HostError;
use prw_pr::mainred::Main;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::points::Points;
use crate::read;
use crate::rules::mainrun::MainRun;
use crate::rules::storywait::{RunStatus, WaitCandidate, WaitCheck};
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
        let candidates: Vec<WaitCandidate<'_>> = tickets
            .iter()
            .map(|ticket| WaitCandidate {
                ticket,
                has_merged: merged.iter().any(|one| {
                    one.ticket
                        .as_ref()
                        .is_some_and(|t| t.as_str() == ticket.as_str())
                }),
                is_finishing_step: matches!(
                    Ticket::of(conn, ticket).step(),
                    Some(Step::Pr | Step::Finishing | Step::Local)
                ),
            })
            .collect();
        if let Some(open) = WaitCheck::finishing_ticket(&candidates) {
            return Some(Wait::Finishing(open));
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
        let kept = Main::of(repo.name.as_str()).ci(conn);
        let main = MainRun::of(kept.as_ref(), commit, &last.merged_at);
        let run = match (WaitCheck::known(commit, kept.as_ref(), main), reads) {
            (Some(known), _) => known,
            (None, Some(reads)) => WaitCheck::from_run(
                commit,
                &prw_pr::mainred::run_of(reads, &repo, commit, &clock::stamp(now)),
            ),
            (None, None) => RunStatus::Unread(HostError::NoProgram.to_string()),
        };
        match run {
            RunStatus::GreenOrNone => None,
            RunStatus::Running {
                sha,
                name,
                status,
                url,
                started,
            } => Some(Wait::Running {
                sha,
                name,
                status,
                url,
                started,
            }),
            RunStatus::Red { name, url, sha } => Some(Wait::Red { name, url, sha }),
            RunStatus::Unread(why) => Some(Wait::Unread(why)),
        }
    }

    pub(crate) fn said(&self, now: i64) -> (String, String) {
        match self {
            Wait::Teammate(wait) => (wait.text(), wait.url.clone()),
            Wait::Finishing(key) => (WaitCheck::said_finishing(key), String::new()),
            Wait::Running {
                sha,
                name,
                status,
                url,
                started,
            } => {
                let when = clock::parse(started).map(|at| clock::when(at, now));
                (
                    WaitCheck::said_running(sha, name, status, when.as_deref()),
                    url.clone(),
                )
            }
            Wait::Red { name, url, sha } => (WaitCheck::said_red(name, sha), url.clone()),
            Wait::Unread(why) => (WaitCheck::said_unread(why), String::new()),
        }
    }
}

#[cfg(test)]
#[path = "tests/storywait.rs"]
mod tests;
