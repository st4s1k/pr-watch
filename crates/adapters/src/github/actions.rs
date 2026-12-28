use serde_json::Value;

use super::checkspage::ChecksPage;
use super::runlist::RunList;
use super::{encode, GithubApi, LIMIT};
use prw_core::githost::{CheckRun, RunFilter, RunJob, WorkflowRun, Wrote};
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::settings::Repo;

pub(super) struct GithubActions<'a> {
    pub(super) github: &'a GithubApi,
    pub(super) repo: &'a Repo,
}

impl GithubActions<'_> {
    fn commit_runs(&self, commit: &str) -> Result<RunList, Error> {
        let path = format!(
            "repos/{}/commits/{commit}/check-runs?per_page=100",
            self.repo.repo
        );
        let pages = self
            .github
            .api
            .page_bodies(&self.repo.host, &path, LIMIT, ChecksPage::MOST)
            .map_err(Error::from_failed)?;
        if pages.unread.is_some() {
            return Err(ChecksPage::too_many(commit));
        }
        RunList::read(&pages.bodies).map_err(|why| Error::Garbled {
            what: "GitHub's checks".into(),
            why,
        })
    }

    pub(super) fn job_log(&self, id: &str) -> Result<String, Error> {
        let path = format!("repos/{}/actions/jobs/{id}/logs", self.repo.repo);
        let bytes = self
            .github
            .api
            .read_bytes(&self.repo.host, &path, &[], LIMIT)
            .map_err(Error::from_failed)?;
        Ok(String::from_utf8(bytes)
            .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned()))
    }

    pub(super) fn failed_runs(&self, head: &CommitSha) -> Result<Vec<String>, Error> {
        let path = format!(
            "repos/{}/actions/runs?head_sha={head}&status=completed&per_page=100",
            self.repo.repo
        );
        let out = self.github.read(self.repo, &path)?;
        RunList::failed_run_ids(&out).map_err(|why| GithubApi::garbled(self.repo, why))
    }

    pub(super) fn failed_checks(&self, commit: &str) -> Result<u64, Error> {
        Ok(self.commit_runs(commit)?.failed())
    }

    pub(super) fn check_runs(&self, commit: &str) -> Result<Vec<CheckRun>, Error> {
        Ok(self.commit_runs(commit)?.runs())
    }

    pub(super) fn workflow_runs(&self, filter: &RunFilter) -> Result<Vec<WorkflowRun>, Error> {
        let mut path = format!("repos/{}/actions/runs?per_page=50", self.repo.repo);
        if let Some(branch) = &filter.branch {
            path.push_str("&branch=");
            path.push_str(&encode(branch, false));
        }
        if let Some(head) = &filter.head {
            path.push_str("&head_sha=");
            path.push_str(&encode(head, false));
        }
        let out = self.github.read(self.repo, &path)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's workflow runs".into(),
            why,
        })?;
        let needle = filter.workflow.as_deref().map(str::to_ascii_lowercase);
        Ok(data["workflow_runs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| {
                needle.as_ref().is_none_or(|wanted| {
                    let name = one["name"].as_str().unwrap_or_default();
                    let wf_path = one["path"].as_str().unwrap_or_default();
                    name.to_ascii_lowercase().contains(wanted)
                        || wf_path.to_ascii_lowercase().contains(wanted)
                })
            })
            .filter_map(|one| {
                let id = one["id"].as_u64()?.to_string();
                Some(WorkflowRun {
                    id,
                    name: one["name"].as_str().unwrap_or_default().to_string(),
                    status: one["status"].as_str().unwrap_or_default().to_string(),
                    conclusion: one["conclusion"].as_str().unwrap_or_default().to_string(),
                    attempt: u32::try_from(one["run_attempt"].as_u64().unwrap_or(1))
                        .unwrap_or(u32::MAX),
                    head_sha: one["head_sha"].as_str().unwrap_or_default().to_string(),
                    base_sha: one["pull_requests"][0]["base"]["sha"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    event: one["event"].as_str().unwrap_or_default().to_string(),
                })
            })
            .collect())
    }

    pub(super) fn run_jobs(&self, run: &str, attempt: Option<u32>) -> Result<Vec<RunJob>, Error> {
        let path = match attempt {
            Some(attempt) => format!(
                "repos/{}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100",
                self.repo.repo
            ),
            None => format!(
                "repos/{}/actions/runs/{run}/jobs?per_page=100",
                self.repo.repo
            ),
        };
        let out = self.github.read(self.repo, &path)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's run jobs".into(),
            why,
        })?;
        Ok(data["jobs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| {
                let id = one["id"].as_u64()?.to_string();
                Some(RunJob {
                    id,
                    name: one["name"].as_str().unwrap_or_default().to_string(),
                    status: one["status"].as_str().unwrap_or_default().to_string(),
                    conclusion: one["conclusion"].as_str().unwrap_or_default().to_string(),
                    attempt: u32::try_from(one["run_attempt"].as_u64().unwrap_or(1))
                        .unwrap_or(u32::MAX),
                })
            })
            .collect())
    }

    pub(super) fn rerun_failed(&self, run: &str) -> Wrote {
        let path = format!(
            "repos/{}/actions/runs/{run}/rerun-failed-jobs",
            self.repo.repo
        );
        self.github.write_rest(self.repo, "POST", &path, None)
    }
}
