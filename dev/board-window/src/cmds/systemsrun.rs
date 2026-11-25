// One run of the three systems on the private github.com copy, for the check after a release (systemsday.rs): the commit goes to the branch
// ci/<sha7> there (by its URL, not origin: the company server gets no branch), its run of .github/workflows/rust.yml is looked
// at with gh every 30 s, each job's conclusion is read, and the branch is deleted at the end. A failed job's log is saved the
// moment its job ends, and its first error is said. Everything gh and git print goes into the log. The twin of
// runner/ts/systemsworld.mjs and systemslog.ts. The push and the real gh are not tested (no test pushes or runs gh):
// tests/systemsrun.rs watches a run through a made-up gh.
use super::systemsday::{SYSTEMS, WAIT_MINUTES};
use crate::queue::Queue;
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const COPY: &str = "st4s1k/pr-watch";
const WAIT: u64 = WAIT_MINUTES * 60; // seconds the whole run may take
const FIND: u64 = 120; // seconds to find the run after the push
const EVERY: u64 = 30; // seconds between two looks at the run

static STAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S+Z\s+").expect("a fixed pattern")); // the time gh puts before each log line
static ERROR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^error(\[\w+\])?:\s*").expect("a fixed pattern"));
static COLUMN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(:\d+):\d+$").expect("a fixed pattern"));

/// One step of a job, as gh names it
pub struct Step {
    pub name: String,
    pub conclusion: String,
}

/// What a failed job's log says, for the queue.log line: the failed step's name, the first `error` line without "error: ", and
/// the file and line of the `-->` line that follows it. No `error` line: the `##[error]` line
pub fn first_error(steps: &[Step], log: &str) -> String {
    let step = steps
        .iter()
        .find(|s| s.conclusion == "failure")
        .map_or("", |s| s.name.as_str());
    let lines: Vec<String> = log
        .split('\n')
        .map(|l| STAMP.replace(l, "").trim_end().to_string())
        .collect();
    let what = match lines.iter().position(|l| l.starts_with("error")) {
        Some(at) => {
            let place = lines
                .iter()
                .skip(at + 1)
                .take(5)
                .find(|l| l.trim_start().starts_with("-->"));
            let file = place.map(|l| {
                COLUMN
                    .replace(l.trim_start().trim_start_matches("-->").trim_start(), "$1")
                    .to_string()
            }); // the column is dropped
            let error = ERROR.replace(&lines[at], "").to_string();
            file.filter(|f| !f.is_empty())
                .map_or(error.clone(), |f| format!("{error}, {f}"))
        }
        None => lines
            .iter()
            .find_map(|l| l.strip_prefix("##[error]"))
            .unwrap_or("")
            .to_string(),
    };
    [step, what.as_str()]
        .iter()
        .filter(|w| !w.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(": ")
}

/// What a run's watch needs of the world: gh, the clock and the run's log
pub trait RunWorld {
    /// `gh <args>` with `seconds` at most: what it printed, nothing when it failed. The call and what came back go into the log
    fn gh(&mut self, seconds: u64, args: &[&str]) -> String;
    fn pause(&mut self, seconds: u64);
    /// The time in seconds (the wall clock: a Mac that slept has used its wait)
    fn now(&mut self) -> u64;
    /// More text at the end of the run's log
    fn log(&mut self, text: &str);
}

/// The jobs of run `id` (name, status, conclusion, databaseId, steps); none when gh did not answer
fn jobs_of(w: &mut dyn RunWorld, id: &str) -> Vec<Value> {
    let printed = w.gh(60, &["run", "view", id, "--repo", COPY, "--json", "jobs"]);
    let json: Value = serde_json::from_str(&printed).unwrap_or_default(); // not json: gh said why in the log
    json["jobs"].as_array().cloned().unwrap_or_default()
}

/// No system has answered yet
fn silent() -> BTreeMap<String, String> {
    SYSTEMS
        .iter()
        .map(|s| (s.to_string(), String::new()))
        .collect()
}

/// The log of the failed job is saved the moment its job ends (gh run view --log-failed refuses while the run is still in
/// progress, so the job's own log by gh api: the maintainer, 2026-11-07), under its system's name; `say`(system, text) puts what
/// went wrong into queue.log
fn save_failed(w: &mut dyn RunWorld, job: &Value, say: &mut dyn FnMut(&str, &str)) {
    let name = job["name"].as_str().unwrap_or("");
    w.log(&format!("== {name} ==\n"));
    let text = w.gh(
        120,
        &[
            "api",
            &format!("repos/{COPY}/actions/jobs/{}/logs", job["databaseId"]),
            "--allow-escape-sequences",
        ],
    );
    if text.is_empty() {
        return say(name, &format!("no log for {name}"));
    }
    w.log(&format!("{text}\n"));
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
    let error = first_error(&steps, &text);
    say(
        name,
        if error.is_empty() {
            "no error line in its log"
        } else {
            &error
        },
    );
}

/// Looks at run `id` every `every` seconds until the three jobs are done or `wait` seconds have passed; a job that failed has
/// its log saved at once. Each system's conclusion ("" when its job did not finish)
pub fn watch_run(
    w: &mut dyn RunWorld,
    id: &str,
    say: &mut dyn FnMut(&str, &str),
    wait: u64,
    every: u64,
) -> BTreeMap<String, String> {
    let mut seen: Vec<String> = vec![];
    let until = w.now() + wait;
    loop {
        let jobs = jobs_of(w, id);
        let mut answer = silent();
        for job in jobs.iter().filter(|j| j["status"] == "completed") {
            let (name, conclusion) = (
                job["name"].as_str().unwrap_or(""),
                job["conclusion"].as_str().unwrap_or(""),
            );
            if conclusion == "failure" && !seen.iter().any(|s| s == name) {
                seen.push(name.to_string());
                save_failed(w, job, say);
            }
            if let Some(said) = answer.get_mut(name) {
                *said = conclusion.to_string();
            }
        }
        if answer.values().all(|a| !a.is_empty()) || w.now() + every > until {
            return answer;
        }
        w.pause(every);
    }
}

/// A run that is not done is stopped (a cancelled run keeps no log, which is why the failed ones were saved first)
pub fn after_run(
    w: &mut dyn RunWorld,
    id: &str,
    answer: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    if answer.values().any(String::is_empty) {
        w.gh(60, &["run", "cancel", id, "--repo", COPY]);
    }
    answer
}

/// The ids of the runs of the workflow for `sha` (newest first)
fn runs_of(w: &mut dyn RunWorld, sha: &str) -> Vec<String> {
    let printed = w.gh(
        60,
        &[
            "run",
            "list",
            "--repo",
            COPY,
            "--workflow",
            "rust.yml",
            "--commit",
            sha,
            "--json",
            "databaseId",
            "--limit",
            "20",
        ],
    );
    let json: Value = serde_json::from_str(&printed).unwrap_or_default(); // not json: gh said why in the log
    json.as_array()
        .map(|runs| runs.iter().map(|r| r["databaseId"].to_string()).collect())
        .unwrap_or_default()
}

/// The newest run for `sha` that was not there before the push (`old`: the ones that were, an earlier try of the same commit);
/// none when none shows within FIND seconds
fn find_run(w: &mut dyn RunWorld, sha: &str, old: &[String]) -> Option<String> {
    for _ in 0..=FIND / 10 {
        if let Some(id) = runs_of(w, sha).into_iter().find(|r| !old.contains(r)) {
            return Some(id);
        }
        w.pause(10);
    }
    None
}

/// gh for real, in the clone, on github.com; the run's log file
struct Real {
    repo: PathBuf,
    log: PathBuf,
}

impl RunWorld for Real {
    fn gh(&mut self, seconds: u64, args: &[&str]) -> String {
        let call: Vec<String> = ["/usr/bin/env", "GH_HOST=github.com", "gh"]
            .iter()
            .chain(args)
            .map(|a| a.to_string())
            .collect();
        let ran = crate::slow::ran(&call, &self.repo, Duration::from_secs(seconds));
        let back = match &ran {
            Ok(printed) => printed.clone(),
            Err(why) => format!("{}\n", why.to_string().replacen("env:", "gh:", 1)), // the call goes through env
        };
        self.log(&format!("$ gh {}\n{back}", args.join(" ")));
        ran.unwrap_or_default()
    }

    fn pause(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn now(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn log(&mut self, text: &str) {
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
        {
            let _ = file.write_all(text.as_bytes());
        }
    }
}

/// Pushes `sha` to ci/<sha7> from the clone (it has the commit), watches the run, reads the three conclusions and deletes the
/// branch, on every way out; `say`(system, text) is a queue.log word for a system. A push that fails, or no run found: no answer
pub fn run_systems(
    q: &Queue,
    sha: &str,
    log: &Path,
    say: &mut dyn FnMut(&str, &str),
) -> BTreeMap<String, String> {
    let _ = log.parent().map(fs::create_dir_all);
    let _ = fs::write(log, "");
    let mut w = Real {
        repo: q.branch.repo.clone(),
        log: log.to_path_buf(),
    };
    let url = format!("https://github.com/{COPY}.git"); // by its URL, not origin
    let branch = format!("ci/{}", crate::ship::short(sha));
    let git = |w: &mut Real, args: &[&str], shown: &str| {
        let ran = q.branch.run(&q.branch.repo, args, "");
        w.log(&format!(
            "$ git push {url} {shown}\n{}{}",
            ran.stdout, ran.stderr
        ));
        ran.ok()
    };
    let old = runs_of(&mut w, sha);
    let target = format!("{sha}:refs/heads/{branch}");
    let mut answer = silent();
    if git(&mut w, &["push", &url, &target, "--force"], &target) {
        let pushed = w.now();
        if let Some(id) = find_run(&mut w, sha, &old) {
            let left = WAIT.saturating_sub(w.now().saturating_sub(pushed)).max(1);
            let watched = watch_run(&mut w, &id, say, left, EVERY);
            answer = after_run(&mut w, &id, watched);
        }
    }
    git(
        &mut w,
        &["push", &url, "--delete", &branch],
        &format!("--delete {branch}"),
    );
    answer
}
