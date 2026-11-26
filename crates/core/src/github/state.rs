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
            Word::Merged => pr
                .get("mergeCommit")
                .and_then(Self::merge_sha)
                .map_or(PrState::Unknown, |sha| PrState::Merged { sha }),
            Word::Closed => PrState::Closed,
            Word::Other => PrState::Unknown,
        }
    }

    fn merge_sha(commit: &Value) -> Option<String> {
        match commit {
            Value::Null => Some(String::new()),
            named => named.get("oid")?.as_str().map(String::from),
        }
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;
