//! What GitHub says a PR is, parsed once: open, merged (with the merge commit), closed, or unknown.
use serde::Deserialize;
use serde_json::Value;

/// A PR's state as GitHub says it now. `Unknown` is any answer that is not one of the three, or none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrState {
    Open,
    /// Merged, with the merge commit's sha (empty when GitHub names none).
    Merged {
        sha: String,
    },
    Closed,
    Unknown,
}

/// The words GitHub gives a PR's state; any other word is `Other`.
#[derive(serde::Deserialize)]
enum Word {
    #[serde(rename = "OPEN")]
    Open,
    #[serde(rename = "MERGED")]
    Merged,
    #[serde(rename = "CLOSED")]
    Closed,
    #[serde(other)]
    Other,
}

impl PrState {
    /// The state of `gh pr view --json state,mergeCommit`.
    pub(super) fn parse(pr: &Value) -> PrState {
        match Word::deserialize(&pr["state"]).unwrap_or(Word::Other) {
            Word::Open => PrState::Open,
            Word::Merged => PrState::Merged {
                sha: pr["mergeCommit"]["oid"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            },
            Word::Closed => PrState::Closed,
            Word::Other => PrState::Unknown,
        }
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;
