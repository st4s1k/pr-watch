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

pub(super) struct RunList(Vec<Value>);

impl RunList {
    pub(super) fn read(pages: &[String]) -> Result<RunList, serde_json::Error> {
        let mut all = Vec::new();
        for page in pages {
            let raw: RawRuns = serde_json::from_str(page)?;
            all.extend(raw.check_runs);
        }
        Ok(RunList(all))
    }

    pub(super) fn runs(&self) -> Vec<CheckRun> {
        self.0.iter().map(|one| Self::run(&Fields(one))).collect()
    }

    pub(super) fn failed(&self) -> u64 {
        self.0.iter().filter(|one| Self::is_failed(one)).count() as u64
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
