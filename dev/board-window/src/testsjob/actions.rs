use super::world::Real as TestsReal;
use crate::cmds::systemsrun::{self, Step, COPY};
use crate::cmds::windowstest::runs_of_commit;
use crate::github::Github;
use crate::ship::cargo::Cargo;
use crate::ship::ciworld::RealCi;
use crate::ship::world::Real as Ship;
use crate::Error;
use lazy_regex::regex;
use reqwest::Method;
use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

pub const WORKFLOW: &str = "rust.yml";
pub const RELEASE_BRANCH: &str = "ci/release";
pub const RELEASE_GATE_JOBS: [&str; 2] = ["macos-1", "macos-2"];
pub const SEEN_FILE: &str = ".actions-run";
const OWN_EVENTS: [&str; 3] = ["push", "schedule", "workflow_dispatch"];
const HOST: &str = "github.com";
const API_WAIT_SECS: u64 = 60;
const LOG_WAIT_SECS: u64 = 120;
const FIND_SECS: u64 = 120;
const WAIT_SECS: u64 = 45 * 60;
const POLL_SECS: u64 = 20;
const FIND_POLL_SECS: u64 = 10;

pub struct ActionsJob {
    pub name: String,
    pub conclusion: String,
    pub steps: Vec<Step>,
    pub log: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionsRun {
    pub id: String,
    pub sha: String,
    pub passed: bool,
    pub incomplete: bool,
    pub tests: Option<u64>,
    pub failed: Vec<String>,
    pub log: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionsSuite {
    Passed { tests: u64, log: String },
    Failed { failed: Vec<String>, log: String },
    Stopped,
    Unavailable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionsResult {
    pub passed: bool,
    pub tests: u64,
    pub failed: Vec<String>,
    pub incomplete: Vec<String>,
}

impl ActionsResult {
    pub fn parse_jobs(jobs: &[ActionsJob]) -> ActionsResult {
        Self::parse_iter(jobs.iter())
    }

    pub fn parse_release_jobs(jobs: &[ActionsJob]) -> ActionsResult {
        let gating: Vec<&ActionsJob> = jobs
            .iter()
            .filter(|j| RELEASE_GATE_JOBS.contains(&j.name.as_str()))
            .collect();
        let absent: Vec<String> = RELEASE_GATE_JOBS
            .iter()
            .filter(|name| !gating.iter().any(|j| j.name == **name))
            .map(|name| (*name).to_string())
            .collect();
        let mut result = Self::parse_iter(gating.into_iter());
        result.passed &= absent.is_empty();
        result.incomplete.extend(absent);
        result
    }

    fn parse_iter<'a>(jobs: impl Iterator<Item = &'a ActionsJob>) -> ActionsResult {
        let mut tests = 0u64;
        let mut failed: Vec<String> = vec![];
        let mut incomplete: Vec<String> = vec![];
        let mut any_success = false;
        for job in jobs {
            let stripped = strip_timestamps(&job.log);
            tests = tests.saturating_add(Cargo::ran_of(&stripped).unwrap_or(0));
            match job.conclusion.as_str() {
                "success" => any_success = true,
                "skipped" => {}
                "failure" => {
                    let failures = Cargo::nextest_failures(&stripped);
                    if failures.is_empty() {
                        let err = systemsrun::first_error(&job.steps, &job.log);
                        let detail = if err.is_empty() {
                            "failure".to_string()
                        } else {
                            err
                        };
                        let line = format!("FAIL cargo: {}: {detail}", job.name);
                        if !failed.contains(&line) {
                            failed.push(line);
                        }
                    } else {
                        for line in failures {
                            if !failed.contains(&line) {
                                failed.push(line);
                            }
                        }
                    }
                }
                _ => {
                    if !job.name.is_empty() && !incomplete.contains(&job.name) {
                        incomplete.push(job.name.clone());
                    }
                }
            }
        }
        ActionsResult {
            passed: failed.is_empty() && incomplete.is_empty() && any_success,
            tests,
            failed,
            incomplete,
        }
    }
}

enum FoundRun {
    Found(String),
    Stopped,
    TimedOut,
}

pub struct ActionsClient<'a> {
    ship: &'a Ship,
    github: Github,
    require_github_origin: bool,
    find_limit: Duration,
    wait_limit: Duration,
    find_poll: Duration,
    poll: Duration,
}

impl<'a> ActionsClient<'a> {
    pub fn new(ship: &'a Ship) -> Self {
        Self {
            ship,
            github: Github::new(),
            require_github_origin: true,
            find_limit: Duration::from_secs(FIND_SECS),
            wait_limit: Duration::from_secs(WAIT_SECS),
            find_poll: Duration::from_secs(FIND_POLL_SECS),
            poll: Duration::from_secs(POLL_SECS),
        }
    }

    pub fn from_real(real: &'a TestsReal) -> Self {
        Self::new(&real.ship)
    }

    #[must_use]
    pub fn with_test_options(
        mut self,
        find_limit: Duration,
        wait_limit: Duration,
        poll: Duration,
    ) -> Self {
        self.require_github_origin = false;
        self.find_limit = find_limit;
        self.wait_limit = wait_limit;
        self.find_poll = poll;
        self.poll = poll;
        self
    }

    pub fn run_suite(
        &self,
        sha: &str,
        log_path: &str,
        stopped: &mut dyn FnMut() -> bool,
    ) -> ActionsSuite {
        if self.require_github_origin && !RealCi::has_github_origin(self.ship) {
            return ActionsSuite::Unavailable("no github origin".to_string());
        }
        if stopped() {
            return ActionsSuite::Stopped;
        }
        let full = self.ship.git(&["rev-parse", sha]).stdout.trim().to_string();
        let commit = if full.is_empty() { sha } else { full.as_str() };
        let runs = match self.runs_for(commit) {
            Ok(runs) => runs,
            Err(why) => return ActionsSuite::Unavailable(why.to_string()),
        };
        if let Some(done) = runs
            .iter()
            .find(|r| {
                r["status"] == "completed"
                    && matches!(r["conclusion"].as_str(), Some("success" | "failure"))
            })
            .and_then(run_id)
        {
            if let passed @ ActionsSuite::Passed { .. } = self.collect_result(&done, log_path) {
                return passed;
            }
        }
        if let Some(active) = runs
            .iter()
            .find(|r| r["status"] != "completed")
            .and_then(run_id)
        {
            return self.watch_run(&active, log_path, stopped);
        }
        let old: Vec<String> = runs.iter().filter_map(run_id).collect();
        if !old.is_empty() {
            self.delete_release_branch();
        }
        let target = format!("{commit}:refs/heads/{RELEASE_BRANCH}");
        if !self.push_origin(&[&target, "--force"]) {
            return ActionsSuite::Unavailable(format!("could not push {RELEASE_BRANCH}"));
        }
        match self.find_run(commit, &old, stopped) {
            FoundRun::Stopped => {
                self.delete_release_branch();
                ActionsSuite::Stopped
            }
            FoundRun::TimedOut => {
                self.delete_release_branch();
                ActionsSuite::Unavailable("github actions run did not start".to_string())
            }
            FoundRun::Found(id) => {
                let out = self.watch_run(&id, log_path, stopped);
                self.delete_release_branch();
                out
            }
        }
    }

    pub fn latest_run(
        &self,
        seen_id: &str,
        log_for: &mut dyn FnMut(&str) -> String,
    ) -> Option<ActionsRun> {
        if self.require_github_origin && !RealCi::has_github_origin(self.ship) {
            return None;
        }
        let printed = self
            .github
            .get(
                HOST,
                &format!(
                    "repos/{COPY}/actions/workflows/{WORKFLOW}/runs?branch=main&status=completed&per_page=30"
                ),
                Duration::from_secs(API_WAIT_SECS),
            )
            .ok()?;
        let json: Value = serde_json::from_str(&printed).ok()?;
        let run = json["workflow_runs"].as_array()?.iter().find(|r| {
            matches!(r["conclusion"].as_str(), Some("success" | "failure")) && is_own_run(r)
        })?;
        let id = run_id(run)?;
        let sha = run["head_sha"].as_str().unwrap_or("").to_string();
        if sha.is_empty() {
            return None;
        }
        let conclusion = run["conclusion"].as_str().unwrap_or("");
        if id == seen_id {
            return Some(ActionsRun {
                id,
                sha,
                passed: conclusion == "success",
                incomplete: false,
                tests: None,
                failed: vec![],
                log: String::new(),
            });
        }
        let jobs = self.jobs_of(&id)?;
        let log_path = log_for(&sha);
        let parsed = self.fetch_jobs(&jobs);
        write_combined_log(&log_path, &parsed);
        let result = ActionsResult::parse_release_jobs(&parsed);
        let incomplete = !result.passed && result.failed.is_empty();
        Some(ActionsRun {
            id,
            sha,
            passed: result.passed,
            incomplete,
            tests: (result.tests > 0).then_some(result.tests),
            failed: result.failed,
            log: log_path,
        })
    }

    fn push_origin(&self, extra: &[&str]) -> bool {
        let cred = Github::git_credential_args(&self.ship.q.tools);
        let mut args: Vec<&str> = cred.iter().map(String::as_str).collect();
        args.extend_from_slice(&["push", "-q", "origin"]);
        args.extend_from_slice(extra);
        self.ship
            .q
            .branch
            .quiet(&self.ship.q.branch.repo, &args, self.ship.loud)
    }

    fn delete_release_branch(&self) {
        let _ = self.push_origin(&["--delete", RELEASE_BRANCH]);
    }

    fn runs_for(&self, commit: &str) -> Result<Vec<Value>, Error> {
        let printed = self.github.get(
            HOST,
            &format!(
                "repos/{COPY}/actions/workflows/{WORKFLOW}/runs?head_sha={commit}&per_page=20"
            ),
            Duration::from_secs(API_WAIT_SECS),
        )?;
        let json: Value = serde_json::from_str(&printed)
            .map_err(|why| Error::Unread(format!("bad github json: {why}")))?;
        Ok(json["workflow_runs"]
            .as_array()
            .map(|runs| {
                runs.iter()
                    .filter(|run| runs_of_commit(run))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default())
    }

    fn find_run(
        &self,
        commit: &str,
        old: &[String],
        stopped: &mut dyn FnMut() -> bool,
    ) -> FoundRun {
        let began = Instant::now();
        loop {
            if stopped() {
                return FoundRun::Stopped;
            }
            if let Ok(runs) = self.runs_for(commit) {
                if let Some(id) = runs.iter().filter_map(run_id).find(|id| !old.contains(id)) {
                    return FoundRun::Found(id);
                }
            }
            if began.elapsed() >= self.find_limit {
                return FoundRun::TimedOut;
            }
            std::thread::sleep(self.find_poll);
        }
    }

    fn watch_run(
        &self,
        run_id: &str,
        log_path: &str,
        stopped: &mut dyn FnMut() -> bool,
    ) -> ActionsSuite {
        let began = Instant::now();
        loop {
            if stopped() {
                self.cancel_run(run_id);
                return ActionsSuite::Stopped;
            }
            if let Some(jobs) = self.jobs_of(run_id) {
                if gating_done(&jobs) || (!jobs.is_empty() && all_done(&jobs)) {
                    return self.finish_jobs(&jobs, log_path);
                }
            }
            if began.elapsed() >= self.wait_limit {
                self.cancel_run(run_id);
                return ActionsSuite::Unavailable("github actions timed out".to_string());
            }
            std::thread::sleep(self.poll);
        }
    }

    fn collect_result(&self, run_id: &str, log_path: &str) -> ActionsSuite {
        let Some(jobs) = self.jobs_of(run_id) else {
            return ActionsSuite::Unavailable("could not read github actions jobs".to_string());
        };
        if jobs.is_empty() {
            return ActionsSuite::Unavailable("github actions run has no jobs".to_string());
        }
        self.finish_jobs(&jobs, log_path)
    }

    fn finish_jobs(&self, jobs: &[Value], log_path: &str) -> ActionsSuite {
        let parsed = self.fetch_jobs(jobs);
        write_combined_log(log_path, &parsed);
        let result = ActionsResult::parse_release_jobs(&parsed);
        if !result.failed.is_empty() {
            ActionsSuite::Failed {
                failed: result.failed,
                log: log_path.to_string(),
            }
        } else if result.passed {
            ActionsSuite::Passed {
                tests: result.tests,
                log: log_path.to_string(),
            }
        } else {
            ActionsSuite::Unavailable("github actions gating job did not complete".to_string())
        }
    }

    fn jobs_of(&self, run_id: &str) -> Option<Vec<Value>> {
        let printed = self
            .github
            .get(
                HOST,
                &format!("repos/{COPY}/actions/runs/{run_id}/jobs?per_page=100"),
                Duration::from_secs(API_WAIT_SECS),
            )
            .ok()?;
        let json: Value = serde_json::from_str(&printed).ok()?;
        json["jobs"].as_array().cloned()
    }

    fn fetch_jobs(&self, jobs: &[Value]) -> Vec<ActionsJob> {
        jobs.iter()
            .map(|job| {
                let id = run_id(job).unwrap_or_default();
                let name = job["name"].as_str().unwrap_or("").to_string();
                let conclusion = job["conclusion"].as_str().unwrap_or("").to_string();
                let word = |step: &Value, key: &str| step[key].as_str().unwrap_or("").to_string();
                let steps = job["steps"]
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
                let log = if id.is_empty() {
                    String::new()
                } else {
                    self.github
                        .get(
                            HOST,
                            &format!("repos/{COPY}/actions/jobs/{id}/logs"),
                            Duration::from_secs(LOG_WAIT_SECS),
                        )
                        .unwrap_or_default()
                };
                ActionsJob {
                    name,
                    conclusion,
                    steps,
                    log,
                }
            })
            .collect()
    }

    fn cancel_run(&self, run_id: &str) {
        let _ = self.github.write(
            HOST,
            Method::POST,
            &format!("repos/{COPY}/actions/runs/{run_id}/cancel"),
            None,
            Duration::from_secs(API_WAIT_SECS),
        );
    }
}

fn gating_done(jobs: &[Value]) -> bool {
    RELEASE_GATE_JOBS.iter().all(|name| {
        jobs.iter()
            .any(|j| j["name"].as_str() == Some(*name) && j["status"] == "completed")
    })
}

fn all_done(jobs: &[Value]) -> bool {
    jobs.iter().all(|j| j["status"] == "completed")
}

fn is_own_run(run: &Value) -> bool {
    let Some(event) = run["event"].as_str() else {
        return false;
    };
    if !OWN_EVENTS.contains(&event) {
        return false;
    }
    run["head_repository"]["full_name"]
        .as_str()
        .is_some_and(|repo| repo.eq_ignore_ascii_case(COPY))
}

fn run_id(value: &Value) -> Option<String> {
    value["id"]
        .as_u64()
        .map(|n| n.to_string())
        .or_else(|| value["id"].as_str().map(String::from))
}

pub fn strip_timestamps(log: &str) -> String {
    log.split('\n')
        .map(|l| regex!(r"^\S+Z\s+").replace(l, "").trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

fn write_combined_log(log_path: &str, jobs: &[ActionsJob]) {
    if log_path.is_empty() {
        return;
    }
    let path = Path::new(log_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut combined = String::new();
    for job in jobs {
        let _ = writeln!(combined, "== {} ==", job.name);
        combined.push_str(&job.log);
        if !job.log.ends_with('\n') {
            combined.push('\n');
        }
    }
    let _ = fs::write(path, combined);
}
