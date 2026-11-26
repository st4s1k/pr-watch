use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrState {
    Open,
    Merged { sha: String },
    Closed,
    Unknown,
}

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
