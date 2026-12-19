use prw_core::githost::CheckRun;
use serde::Deserialize;
use serde_json::Value;

use super::fields::Fields;

#[derive(Deserialize)]
struct RawRuns {
    check_runs: Vec<Value>,
}

#[derive(Deserialize)]
struct RawWorkflowRuns {
    workflow_runs: Vec<Value>,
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
                .filter(|one| Self::is_failed(one))
                .count() as u64
        })
    }

    pub(super) fn failed_run_ids(text: &str) -> Result<Vec<String>, serde_json::Error> {
        let raw: RawWorkflowRuns = serde_json::from_str(text)?;
        Ok(raw
            .workflow_runs
            .iter()
            .filter(|one| Self::is_failed(one))
            .filter_map(|one| one["id"].as_u64().map(|id| id.to_string()))
            .collect())
    }

    fn is_failed(one: &Value) -> bool {
        matches!(one["conclusion"].as_str(), Some("failure" | "timed_out"))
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
