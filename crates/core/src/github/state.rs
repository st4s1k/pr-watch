//! What GitHub says a PR is, parsed once: open, merged (with the merge commit), closed, or unknown.
use serde::Deserialize;
use serde_json::Value;

use super::GithubPr;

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

impl GithubPr<'_> {
    /// The PR's state; `Unknown` when GitHub does not answer.
    pub fn state(&self) -> PrState {
        self.view("state,mergeCommit")
            .map_or(PrState::Unknown, |pr| PrState::parse(&pr))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::PrState;

    #[test]
    fn each_word_of_github_is_one_state() {
        let parse = |state: &str| PrState::parse(&json!({"state": state}));
        assert_eq!(parse("OPEN"), PrState::Open);
        assert_eq!(parse("CLOSED"), PrState::Closed);
        assert_eq!(parse("DRAFT"), PrState::Unknown);
        assert_eq!(PrState::parse(&json!({})), PrState::Unknown);
    }

    #[test]
    fn a_merge_carries_its_commit_when_github_names_one() {
        let merged = json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d5e6f"}});
        assert_eq!(
            PrState::parse(&merged),
            PrState::Merged {
                sha: "1a2b3c4d5e6f".into()
            }
        );
        let bare = PrState::parse(&json!({"state": "MERGED"}));
        assert_eq!(bare, PrState::Merged { sha: String::new() });
    }
}
