use super::cargo::Cargo;
use super::cicheck::{CiCheck, CiRunStatus, CiWorld, WORKFLOW};
use super::cloudcheck::CloudCheck;
use super::release::ShipRelease;
use super::short;
use super::world::Real;
use crate::cmds::devhome::DevHome;
use crate::cmds::systemsrun::{self, Step, COPY};
use crate::control::start::STOPPED;
use crate::control::stop::StopAll;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const GH_WAIT_SECS: u64 = 60;
const LOG_WAIT_SECS: u64 = 120;
pub const MAX_CHECKED_REFS: usize = 32;

pub struct RealCi<'a> {
    real: &'a Real,
    log: PathBuf,
}

impl<'a> RealCi<'a> {
    pub fn from(real: &'a Real, sha: &str) -> Self {
        let log = DevHome::of(&real.q.tools)
            .join("sessions")
            .join(format!("ci-{}.log", short(sha)));
        Self { real, log }
    }

    pub fn has_github_origin(real: &Real) -> bool {
        let url = real.out(&["remote", "get-url", "origin"]);
        url.contains("github.com") && url.contains(COPY)
    }

    pub fn prune_checked_refs(real: &Real, keep: &str) {
        let listed = real.out(&[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname)",
            "refs/ci-checked/",
        ]);
        for old in listed
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty() && *name != keep)
            .skip(MAX_CHECKED_REFS.saturating_sub(1))
        {
            real.quiet(&["update-ref", "-d", old]);
        }
    }

    fn gh(&self, seconds: u64, args: &[&str]) -> Option<String> {
        let call: Vec<String> = ["/usr/bin/env", "GH_HOST=github.com", "gh"]
            .iter()
            .chain(args)
            .map(std::string::ToString::to_string)
            .collect();
        crate::slow::ran(
            &call,
            &self.real.q.branch.repo,
            Duration::from_secs(seconds),
        )
        .ok()
    }

    fn failed_details(&self, job: &Value) -> (Vec<String>, String) {
        let id = &job["databaseId"];
        let text = self
            .gh(
                LOG_WAIT_SECS,
                &[
                    "api",
                    &format!("repos/{COPY}/actions/jobs/{id}/logs"),
                    "--allow-escape-sequences",
                ],
            )
            .unwrap_or_default();
        let _ = self.log.parent().map(fs::create_dir_all);
        let _ = fs::write(&self.log, &text);
        let mut bad = Cargo::failed_tests(&text);
        if bad.is_empty() {
            let word = |step: &Value, key: &str| step[key].as_str().unwrap_or("").to_string();
            let steps: Vec<Step> = job["steps"]
                .as_array()
                .map(|all| {
                    all.iter()
                        .map(|s| Step {
                            name: word(s, "name"),
                            conclusion: word(s, "conclusion"),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let first = systemsrun::first_error(&steps, &text);
            if first.is_empty() {
                bad.push("linux-check".to_string());
            } else {
                bad.push(first);
            }
        }
        (bad, self.log.display().to_string())
    }
}

impl CiWorld for RealCi<'_> {
    fn tree_of(&self, sha: &str) -> Option<String> {
        let tree = self.real.out(&["rev-parse", &format!("{sha}^{{tree}}")]);
        (!tree.is_empty()).then_some(tree)
    }

    fn push_ref(&self, sha: &str, branch: &str) -> bool {
        let target = format!("{sha}:refs/heads/{branch}");
        self.real
            .quiet(&["push", "-q", "origin", &target, "--force"])
    }

    fn delete_ref(&self, branch: &str) {
        self.real
            .quiet(&["push", "-q", "origin", "--delete", branch]);
    }

    fn list_runs(&self, sha: &str) -> Option<Vec<String>> {
        let full = self.real.out(&["rev-parse", sha]);
        let commit = if full.is_empty() { sha } else { full.as_str() };
        let printed = self.gh(
            GH_WAIT_SECS,
            &[
                "run",
                "list",
                "--repo",
                COPY,
                "--workflow",
                WORKFLOW,
                "--commit",
                commit,
                "--json",
                "databaseId",
                "--limit",
                "20",
            ],
        )?;
        let json: Value = serde_json::from_str(&printed).ok()?;
        let runs = json
            .as_array()?
            .iter()
            .filter_map(|r| {
                r["databaseId"]
                    .as_u64()
                    .map(|id| id.to_string())
                    .or_else(|| r["databaseId"].as_str().map(String::from))
            })
            .collect();
        Some(runs)
    }

    fn run_status(&self, run_id: &str) -> CiRunStatus {
        let Some(printed) = self.gh(
            GH_WAIT_SECS,
            &["run", "view", run_id, "--repo", COPY, "--json", "jobs"],
        ) else {
            return CiRunStatus::Running;
        };
        let Ok(json) = serde_json::from_str::<Value>(&printed) else {
            return CiRunStatus::Running;
        };
        let Some(jobs) = json["jobs"].as_array() else {
            return CiRunStatus::Running;
        };
        if jobs.is_empty() || jobs.iter().any(|j| j["status"] != "completed") {
            return CiRunStatus::Running;
        }
        if let Some(failed) = jobs.iter().find(|j| j["conclusion"] == "failure") {
            let (bad, log) = self.failed_details(failed);
            return CiRunStatus::Red { bad, log };
        }
        if jobs.iter().all(|j| j["conclusion"] == "success") {
            CiRunStatus::Green
        } else {
            CiRunStatus::Other("linux-check did not succeed".to_string())
        }
    }

    fn record_checked(&self, sha: &str, tree: &str) -> bool {
        let full = self.real.out(&["rev-parse", sha]);
        if full.is_empty() {
            return false;
        }
        let msg = format!("{} {tree}\nREADY", CloudCheck::CHECKED);
        let tip = self
            .real
            .out(&["commit-tree", tree, "-p", &full, "-m", &msg]);
        let checked = CiCheck::checked_ref_of(&full);
        if tip.is_empty() || !self.real.quiet(&["update-ref", &checked, &tip]) {
            return false;
        }
        Self::prune_checked_refs(self.real, &checked);
        true
    }

    fn sleep(&self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn stopped(&self) -> bool {
        StopAll::stops_now(&fs::read_to_string(self.real.state(STOPPED)).unwrap_or_default())
    }

    fn say(&self, line: &str) {
        ShipRelease::say(self.real, line);
    }
}
