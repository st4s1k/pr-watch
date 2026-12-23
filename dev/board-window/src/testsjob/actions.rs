use super::systems::SystemAnswer;
use crate::actionsapi::{id_of, ActionsApi, Job};
use crate::cmds::systemtest::runs_of_commit;
use crate::github::Github;
use crate::githubrun::{first_error, Step, COPY};
use crate::ship::cargo::Cargo;
use crate::ship::ciworld::RealCi;
use crate::ship::short;
use crate::ship::world::Real as Ship;
use crate::Error;
use jiff::civil::Date;
use lazy_regex::regex;
use serde_json::Value;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

pub const WORKFLOW: &str = "rust.yml";
pub const RELEASE_BRANCH: &str = "ci/release";
pub const RELEASE_GATE_JOBS: [&str; 2] = ["macos-1", "macos-2"];
pub const SEEN_FILE: &str = ".actions-run";
pub const SAID_FILE: &str = ".actions-said";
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

impl ActionsJob {
    fn of(job: Job, log: Option<String>) -> ActionsJob {
        ActionsJob {
            name: job.name,
            conclusion: job.conclusion,
            steps: job.steps,
            log: log.unwrap_or_default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionsRun {
    pub id: String,
    pub night: Date,
    pub sha: String,
    pub passed: bool,
    pub incomplete: bool,
    pub tests: Option<u64>,
    pub failed: Vec<String>,
    pub systems: Vec<SystemAnswer>,
    pub log: String,
    pub systems_log: String,
}

impl ActionsRun {
    fn of_night(run: &Value) -> Result<ActionsRun, Error> {
        let word = |key: &str| run[key].as_str().filter(|word| !word.is_empty());
        let night = word("created_at").and_then(|at| at.get(..10)?.parse().ok());
        let (Some(id), Some(sha), Some(night)) = (id_of(run), word("head_sha"), night) else {
            return Err(Error::Unread(
                "the newest nightly run has no id, commit or date".into(),
            ));
        };
        Ok(ActionsRun {
            id,
            night,
            sha: sha.to_string(),
            passed: run["conclusion"] == "success",
            incomplete: false,
            tests: None,
            failed: vec![],
            systems: vec![],
            log: String::new(),
            systems_log: String::new(),
        })
    }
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
                        let err = first_error(&job.steps, &job.log);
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
    api: ActionsApi,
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
            api: ActionsApi::new(),
            require_github_origin: true,
            find_limit: Duration::from_secs(FIND_SECS),
            wait_limit: Duration::from_secs(WAIT_SECS),
            find_poll: Duration::from_secs(FIND_POLL_SECS),
            poll: Duration::from_secs(POLL_SECS),
        }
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
            .and_then(id_of)
        {
            if let passed @ ActionsSuite::Passed { .. } = self.collect_result(&done, log_path) {
                return passed;
            }
        }
        if let Some(active) = runs
            .iter()
            .find(|r| r["status"] != "completed")
            .and_then(id_of)
        {
            return self.watch_run(&active, log_path, stopped);
        }
        let old: Vec<String> = runs.iter().filter_map(id_of).collect();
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
    ) -> Result<Option<ActionsRun>, Error> {
        let Some(mut night) = self.newest_night()? else {
            return Ok(None);
        };
        if night.id == seen_id {
            return Ok(Some(night));
        }
        let unread = |why: Error| {
            Error::Unread(format!(
                "the nightly run of {} is not read yet: {why}",
                night.night
            ))
        };
        let jobs = self
            .api
            .jobs(&night.id)
            .and_then(|jobs| self.read_jobs(jobs))
            .map_err(unread)?;
        night.log = log_for(&night.sha);
        night.systems_log = Path::new(&night.log)
            .with_file_name(format!("systems-{}-{}.log", short(&night.sha), night.night))
            .display()
            .to_string();
        write_combined_log(&night.log, &jobs);
        write_combined_log(&night.systems_log, &jobs);
        let result = ActionsResult::parse_release_jobs(&jobs);
        night.passed = result.passed;
        night.incomplete = !result.passed && result.failed.is_empty();
        night.tests = (result.tests > 0).then_some(result.tests);
        night.failed = result.failed;
        night.systems = SystemAnswer::all_of(&jobs);
        Ok(Some(night))
    }

    fn newest_night(&self) -> Result<Option<ActionsRun>, Error> {
        if self.require_github_origin && !RealCi::has_github_origin(self.ship) {
            return Ok(None);
        }
        let runs = self
            .api
            .runs_of(WORKFLOW, "branch=main&status=completed&per_page=30")
            .map_err(|why| Error::Unread(format!("the list of nightly runs is not read: {why}")))?;
        runs.iter()
            .find(|run| {
                matches!(
                    run["conclusion"].as_str(),
                    Some("success" | "failure" | "cancelled" | "timed_out")
                ) && is_nightly(run)
            })
            .map(ActionsRun::of_night)
            .transpose()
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
        let mut runs = self
            .api
            .runs_of(WORKFLOW, &format!("head_sha={commit}&per_page=20"))?;
        runs.retain(runs_of_commit);
        Ok(runs)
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
                if let Some(id) = runs.iter().filter_map(id_of).find(|id| !old.contains(id)) {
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
                let _ = self.api.cancel(run_id);
                return ActionsSuite::Stopped;
            }
            if let Ok(jobs) = self.api.jobs(run_id) {
                if gating_done(&jobs) || (!jobs.is_empty() && all_done(&jobs)) {
                    return self.finish_jobs(jobs, log_path);
                }
            }
            if began.elapsed() >= self.wait_limit {
                let _ = self.api.cancel(run_id);
                return ActionsSuite::Unavailable("github actions timed out".to_string());
            }
            std::thread::sleep(self.poll);
        }
    }

    fn collect_result(&self, run_id: &str, log_path: &str) -> ActionsSuite {
        let Ok(jobs) = self.api.jobs(run_id) else {
            return ActionsSuite::Unavailable("could not read github actions jobs".to_string());
        };
        if jobs.is_empty() {
            return ActionsSuite::Unavailable("github actions run has no jobs".to_string());
        }
        self.finish_jobs(jobs, log_path)
    }

    fn finish_jobs(&self, jobs: Vec<Job>, log_path: &str) -> ActionsSuite {
        let mut parsed = Vec::with_capacity(jobs.len());
        for job in jobs {
            let log = match self.api.log(&job.id) {
                Ok(log) => log,
                Err(_) if job.conclusion == "failure" => {
                    return ActionsSuite::Unavailable(
                        "could not read a failed job's log".to_string(),
                    );
                }
                Err(_) => None,
            };
            parsed.push(ActionsJob::of(job, log));
        }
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

    fn read_jobs(&self, jobs: Vec<Job>) -> Result<Vec<ActionsJob>, Error> {
        jobs.into_iter()
            .map(|job| {
                let log = self.api.log(&job.id)?;
                Ok(ActionsJob::of(job, log))
            })
            .collect()
    }
}

fn gating_done(jobs: &[Job]) -> bool {
    RELEASE_GATE_JOBS
        .iter()
        .all(|name| jobs.iter().any(|j| j.name == *name && j.done))
}

fn all_done(jobs: &[Job]) -> bool {
    jobs.iter().all(|j| j.done)
}

fn is_nightly(run: &Value) -> bool {
    run["event"] == "schedule"
        && run["head_repository"]["full_name"]
            .as_str()
            .is_some_and(|repo| repo.eq_ignore_ascii_case(COPY))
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
