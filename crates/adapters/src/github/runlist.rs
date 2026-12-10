use prw_core::githost::CheckRun;
use serde::Deserialize;
use serde_json::Value;

use super::fields::Fields;

#[derive(Deserialize)]
struct RawRuns {
    check_runs: Vec<Value>,
}

pub(super) struct RunList;

impl RunList {
    pub(super) fn read(text: &str) -> Result<Vec<CheckRun>, serde_json::Error> {
        let raw: RawRuns = serde_json::from_str(text)?;
        Ok(raw
            .check_runs
            .iter()
            .map(|one| Self::run(&Fields(one)))
            .collect())
    }

    pub(super) fn failed(text: &str) -> u64 {
        serde_json::from_str::<RawRuns>(text).map_or(0, |raw| {
            raw.check_runs
                .iter()
                .filter(|one| matches!(one["conclusion"].as_str(), Some("failure" | "timed_out")))
                .count() as u64
        })
    }

    fn run(one: &Fields<'_>) -> CheckRun {
        CheckRun {
            name: one.some_text("name"),
            url: one.some_text("details_url"),
            status: one.text("status"),
            conclusion: one.text("conclusion"),
            sha: one.text("head_sha"),
            started: one.text("started_at"),
            completed: one.text("completed_at"),
        }
    }
}

#[cfg(test)]
#[path = "tests/runlist.rs"]
mod tests;
