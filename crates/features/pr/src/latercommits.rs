use prw_core::githost::BranchCommit;
use prw_types::CommitSha;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct LaterCommit {
    pub sha: CommitSha,
    pub title: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct LaterCommits {
    pub new_commits: Vec<LaterCommit>,
    pub more_commits: bool,
}

impl LaterCommits {
    pub fn after(merged_head: &str, history: &[BranchCommit], asked: usize) -> LaterCommits {
        let merged_at = history
            .iter()
            .position(|commit| commit.oid.as_str() == merged_head);
        let later = &history[..merged_at.unwrap_or(history.len())];
        LaterCommits {
            new_commits: later
                .iter()
                .map(|commit| LaterCommit {
                    sha: commit.oid.short(),
                    title: commit.message_headline.clone(),
                })
                .collect(),
            more_commits: merged_at.is_none() && history.len() >= asked,
        }
    }
}

#[cfg(test)]
#[path = "tests/latercommits.rs"]
mod tests;
