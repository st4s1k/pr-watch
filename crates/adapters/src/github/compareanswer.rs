use prw_core::githost::Compared;
use prw_types::commitsha::CommitSha;
use serde::Deserialize;

#[derive(Deserialize)]
struct MergeBase {
    sha: CommitSha,
}

#[derive(Deserialize)]
pub(super) struct CompareAnswer {
    behind_by: u32,
    merge_base_commit: MergeBase,
}

impl CompareAnswer {
    pub fn read(text: &str) -> Result<Compared, serde_json::Error> {
        let answer: CompareAnswer = serde_json::from_str(text)?;
        Ok(Compared {
            behind: answer.behind_by,
            base: answer.merge_base_commit.sha,
        })
    }
}

#[cfg(test)]
#[path = "tests/compareanswer.rs"]
mod tests;
