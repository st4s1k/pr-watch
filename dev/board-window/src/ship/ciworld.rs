use super::cargo::Cargo;
use super::cicheck::{CiCheck, CiRunStatus, CiUnavailable, CiWorld, UNAVAILABLE_FILE, WORKFLOW};
use super::cloudcheck::CloudCheck;
use super::release::ShipRelease;
use super::runnerfail::RunnerFailure;
use super::short;
use super::trainworld::TrainReal;
use super::world::Real;
use crate::actionsapi::{ActionsApi, Job};
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::cmds::systemsrun::{self, COPY};
use crate::control::start::STOPPED;
use crate::control::stop::StopAll;
use crate::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MAX_CHECKED_REFS: usize = 32;

pub struct RealCi<'a> {
    real: &'a Real,
    log: PathBuf,
    api: ActionsApi,
}

impl<'a> RealCi<'a> {
    pub fn from(real: &'a Real, sha: &str) -> Self {
        let log = DevHome::of(&real.q.tools)
            .join("sessions")
            .join(format!("ci-{}.log", short(sha)));
        Self {
            real,
            log,
            api: ActionsApi::new(),
        }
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

    fn job_log(&self, job: &Job) -> String {
        let text = self.api.log(&job.id).unwrap_or_default();
        lazy_regex::regex!(r"(?m)^\d{4}-\d{2}-\d{2}T\S+Z ")
            .replace_all(&text, "")
            .into_owned()
    }

    fn why_refused(said: &str) -> String {
        let lines = || said.lines().map(str::trim).filter(|l| !l.is_empty());
        lines()
            .find(|l| l.contains("rejected]") || l.starts_with("fatal: "))
            .or_else(|| lines().next_back())
            .unwrap_or("git gave no reason")
            .to_string()
    }

    fn failed_status(&self, failed: &[&Job]) -> CiRunStatus {
        let (mut bad, mut joined, mut runner) = (vec![], String::new(), vec![]);
        for job in failed {
            let text = self.job_log(job);
            let _ = writeln!(joined, "== {} ==\n{text}", job.name);
            runner.push(RunnerFailure::why(&job.steps, &text));
            let mut found = Cargo::failed_tests(&text);
            found.extend(systemsrun::error_beside_tests(
                &job.steps,
                &text,
                !found.is_empty(),
            ));
            if found.is_empty() {
                found.push("linux-check".to_string());
            }
            for one in found {
                if !bad.contains(&one) {
                    bad.push(one);
                }
            }
        }
        let _ = self.log.parent().map(fs::create_dir_all);
        let _ = fs::write(&self.log, &joined);
        if let Some(why) = runner.into_iter().collect::<Option<Vec<String>>>() {
            return CiRunStatus::Runner {
                why: why.join("; "),
                log: self.log.display().to_string(),
            };
        }
        CiRunStatus::Red {
            bad,
            log: self.log.display().to_string(),
        }
    }
}

impl CiWorld for RealCi<'_> {
    fn tree_of(&self, sha: &str) -> Option<String> {
        let tree = self.real.out(&["rev-parse", &format!("{sha}^{{tree}}")]);
        (!tree.is_empty()).then_some(tree)
    }

    fn push_ref(&self, sha: &str, branch: &str) -> Result<(), Error> {
        let target = format!("{sha}:refs/heads/{branch}");
        let git = &self.real.q.branch;
        let ran = git.run(&git.repo, &["push", "-q", "origin", &target, "--force"], "");
        if ran.ok() {
            Ok(())
        } else {
            Err(Error::Refused(Self::why_refused(&ran.stderr)))
        }
    }

    fn list_runs(&self, sha: &str, branch: &str) -> Option<Vec<String>> {
        let full = self.real.out(&["rev-parse", sha]);
        let commit = if full.is_empty() { sha } else { full.as_str() };
        self.api.runs(WORKFLOW, commit, branch).ok()
    }

    fn run_status(&self, run_id: &str) -> CiRunStatus {
        let Ok(jobs) = self.api.jobs(run_id) else {
            return CiRunStatus::Running;
        };
        if jobs.is_empty() || jobs.iter().any(|j| !j.done) {
            return CiRunStatus::Running;
        }
        let failed: Vec<&Job> = jobs.iter().filter(|j| j.conclusion == "failure").collect();
        if !failed.is_empty() {
            return self.failed_status(&failed);
        }
        if jobs.iter().any(|j| j.conclusion == "success")
            && jobs
                .iter()
                .all(|j| matches!(j.conclusion.as_str(), "success" | "skipped"))
        {
            CiRunStatus::Green
        } else {
            CiRunStatus::Other("linux-check did not succeed".to_string())
        }
    }

    fn rerun(&self, run_id: &str) -> bool {
        self.api.rerun_failed(run_id).is_ok()
    }

    fn cancel(&self, run_id: &str) {
        let _ = self.api.cancel(run_id);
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

    fn train_in_flight(&self) -> bool {
        TrainReal::led_by_other(self.real)
    }

    fn unavailable_streak(&self) -> u32 {
        fs::read_to_string(self.real.state(UNAVAILABLE_FILE))
            .ok()
            .and_then(|raw| serde_json::from_str::<CiUnavailable>(&raw).ok())
            .map_or(0, |u| u.streak)
    }

    fn record_unavailable(&self, streak: u32, why: &str) {
        let path = self.real.state(UNAVAILABLE_FILE);
        let _ = path.parent().map(fs::create_dir_all);
        let row = CiUnavailable {
            streak,
            why: why.to_string(),
            time: jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string(),
        };
        if let Ok(raw) = serde_json::to_string(&row) {
            let _ = files::put_unique(&path, &raw);
        }
    }

    fn clear_unavailable(&self) {
        let _ = fs::remove_file(self.real.state(UNAVAILABLE_FILE));
    }
}
