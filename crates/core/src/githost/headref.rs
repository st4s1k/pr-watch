use prw_types::commitsha::CommitSha;
use serde::de::Error as _;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchCommit {
    pub oid: CommitSha,
    pub message_headline: String,
}

#[derive(Debug, Deserialize)]
pub struct History {
    pub nodes: Vec<BranchCommit>,
}

#[derive(Debug, Deserialize)]
pub struct Tip {
    pub oid: CommitSha,
    pub history: History,
}

#[derive(Debug, Deserialize)]
pub struct HeadRef {
    pub name: String,
    #[serde(rename = "target")]
    pub tip: Tip,
}

impl HeadRef {
    pub const HISTORY_ASKED: usize = 6;

    pub fn check(&self) -> Result<(), serde_json::Error> {
        let newest = self.tip.history.nodes.first().map(|commit| &commit.oid);
        if newest != Some(&self.tip.oid) {
            return Err(serde_json::Error::custom(format!(
                "the history of {} does not start at its tip {}",
                self.name, self.tip.oid
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/headref.rs"]
mod tests;
