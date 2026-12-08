use prw_core::githost::Compared;
use prw_types::commitsha::CommitSha;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct CompareAnswer {
    behind: u32,
    base: CommitSha,
}

impl CompareAnswer {
    pub fn read(text: &str) -> Result<Compared, serde_json::Error> {
        let answer: CompareAnswer = serde_json::from_str(text)?;
        Ok(Compared {
            behind: answer.behind,
            base: answer.base,
        })
    }
}

#[cfg(test)]
#[path = "tests/compareanswer.rs"]
mod tests;
