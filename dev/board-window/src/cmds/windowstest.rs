use super::brokentests::Broken;
use super::linuxtest::{awaited_as, log_path, named, resolved, InMux};
use super::systemsrun::{first_error, Step, COPY};
use crate::control::mux;
use crate::github::Github;
use crate::ship::short;
use crate::signals::Signals;
use crate::Error;
use reqwest::Method;
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const BRANCH_PREFIX: &str = "windows-test/";
pub const SESSION_PREFIX: &str = "prw-windows-test-";
const HOST: &str = "github.com";
const LIMIT: u64 = 60 * 60;
const FIND: u64 = 120;
const FIND_EVERY: u64 = 10;
const POLL: u64 = 20;
const ASK: Duration = Duration::from_secs(60);
const LOG_WAIT: Duration = Duration::from_secs(120);

pub fn runs_of_commit(run: &Value) -> bool {
    !run["head_branch"]
        .as_str()
        .is_some_and(|branch| branch.starts_with(BRANCH_PREFIX))
}

pub fn branch_name(lane: &str, folder: &Path) -> String {
    format!("{BRANCH_PREFIX}{}", named("", lane, folder))
}

pub struct JobState {
    pub id: String,
    pub done: bool,
    pub conclusion: String,
    pub steps: Vec<Step>,
}

pub trait WindowsWorld {
    fn head(&mut self) -> String;
    fn dirty(&mut self) -> bool;
    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error>;
    fn drop_branch(&mut self, branch: &str);
    fn dispatch(&mut self, branch: &str, tests: &str) -> Result<(), Error>;
    fn runs(&mut self, branch: &str) -> Vec<String>;
    fn job(&mut self, run: &str) -> Option<JobState>;
    fn log(&mut self, job: &str) -> String;
    fn cancel(&mut self, run: &str);
    fn stopped(&mut self) -> bool;
    fn pause(&mut self, seconds: u64);
    fn now(&mut self) -> u64;
    fn say(&mut self, line: &str);
}

pub fn windows_test(w: &mut dyn WindowsWorld, lane: &str, folder: &Path, tests: &str) -> String {
    let branch = branch_name(lane, folder);
    w.drop_branch(&branch);
    let sha = w.head();
    let last = if sha.is_empty() {
        "Windows: skipped, the folder has no commit".to_string()
    } else {
        if w.dirty() {
            w.say(&format!(
                "Windows: uncommitted changes are not tested, HEAD {} is",
                short(&sha)
            ));
        }
        ran(w, &branch, &sha, tests).unwrap_or_else(|why| format!("Windows: skipped, {why}"))
    };
    w.drop_branch(&branch);
    w.say(&last);
    last
}

fn ran(w: &mut dyn WindowsWorld, branch: &str, sha: &str, tests: &str) -> Result<String, Error> {
    let old = w.runs(branch);
    w.push(sha, branch)?;
    w.dispatch(branch, tests).map_err(|why| {
        if why.to_string().contains("HTTP 422") {
            Error::Failed(
                "GitHub refused the dispatch: rebase onto main first, its rust.yml has no inputs yet"
                    .to_string(),
            )
        } else {
            why
        }
    })?;
    let run =
        found(w, branch, &old).ok_or_else(|| Error::Failed("the run did not start".to_string()))?;
    Ok(watched(w, &run))
}

fn found(w: &mut dyn WindowsWorld, branch: &str, old: &[String]) -> Option<String> {
    for _ in 0..=FIND / FIND_EVERY {
        if let Some(run) = w.runs(branch).into_iter().find(|run| !old.contains(run)) {
            return Some(run);
        }
        w.pause(FIND_EVERY);
    }
    None
}

fn watched(w: &mut dyn WindowsWorld, run: &str) -> String {
    let until = w.now() + LIMIT;
    loop {
        if w.stopped() {
            w.cancel(run);
            return "Windows: stopped".to_string();
        }
        if let Some(job) = w.job(run).filter(|job| job.done) {
            return finished(w, &job);
        }
        if w.now() + POLL > until {
            w.cancel(run);
            return "Windows: timed out".to_string();
        }
        w.pause(POLL);
    }
}

fn finished(w: &mut dyn WindowsWorld, job: &JobState) -> String {
    let green = job.conclusion == "success";
    let log = w.log(&job.id);
    let broken = Broken::of(&log);
    if broken.names().is_empty() {
        let error = first_error(&job.steps, &log);
        if !green && !error.is_empty() {
            w.say(&format!("Windows: {error}"));
        }
    } else {
        w.say(&format!("Windows tests: {}", broken.line()));
        for (word, bad) in broken
            .fails
            .iter()
            .map(|bad| ("red", bad))
            .chain(broken.hangs.iter().map(|bad| ("hung", bad)))
        {
            w.say(&format!("Windows {word}: {}: {}", bad.name, bad.error));
        }
    }
    if green {
        "Windows: green"
    } else {
        "Windows: fails"
    }
    .to_string()
}

struct Real {
    folder: PathBuf,
    tools: PathBuf,
    github: Github,
    log: PathBuf,
}

impl Real {
    fn git(&self, args: &[&str]) -> (bool, String, String) {
        let cred = Github::git_credential_args(&self.tools);
        let ran = Command::new("git")
            .args(&cred)
            .arg("-C")
            .arg(&self.folder)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output();
        match ran {
            Ok(out) => (
                out.status.success(),
                String::from_utf8_lossy(&out.stdout).trim().to_string(),
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ),
            Err(why) => (false, String::new(), why.to_string()),
        }
    }

    fn api(&self, path: &str) -> Value {
        self.github
            .get(HOST, path, ASK)
            .ok()
            .and_then(|printed| serde_json::from_str(&printed).ok())
            .unwrap_or_default()
    }
}

impl WindowsWorld for Real {
    fn head(&mut self) -> String {
        self.git(&["rev-parse", "HEAD"]).1
    }

    fn dirty(&mut self) -> bool {
        !self
            .git(&["status", "--porcelain", "--untracked-files=no"])
            .1
            .is_empty()
    }

    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error> {
        let target = format!("{sha}:refs/heads/{branch}");
        let (ok, _, said) = self.git(&["push", "-q", "origin", &target, "--force"]);
        if ok {
            return Ok(());
        }
        let first = said
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("git push failed");
        Err(Error::Failed(first.trim().to_string()))
    }

    fn drop_branch(&mut self, branch: &str) {
        self.git(&["push", "-q", "origin", "--delete", branch]);
    }

    fn dispatch(&mut self, branch: &str, tests: &str) -> Result<(), Error> {
        let body = json!({ "ref": branch, "inputs": { "system": "windows", "tests": tests } });
        self.github
            .write(
                HOST,
                Method::POST,
                &format!("repos/{COPY}/actions/workflows/rust.yml/dispatches"),
                Some(&body),
                ASK,
            )
            .map(|_| ())
    }

    fn runs(&mut self, branch: &str) -> Vec<String> {
        let json = self.api(&format!(
            "repos/{COPY}/actions/workflows/rust.yml/runs?branch={branch}&event=workflow_dispatch&per_page=10"
        ));
        json["workflow_runs"]
            .as_array()
            .map(|runs| {
                runs.iter()
                    .filter_map(|r| r["id"].as_u64())
                    .map(|id| id.to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn job(&mut self, run: &str) -> Option<JobState> {
        let json = self.api(&format!(
            "repos/{COPY}/actions/runs/{run}/jobs?per_page=100"
        ));
        let jobs = json["jobs"].as_array()?;
        let word = |value: &Value, key: &str| value[key].as_str().unwrap_or("").to_string();
        if let Some(job) = jobs.iter().find(|j| j["name"] == "windows") {
            return Some(JobState {
                id: job["id"]
                    .as_u64()
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                done: job["status"] == "completed",
                conclusion: word(job, "conclusion"),
                steps: job["steps"]
                    .as_array()
                    .map(|all| {
                        all.iter()
                            .map(|s| Step {
                                name: word(s, "name"),
                                conclusion: word(s, "conclusion"),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            });
        }
        let state = self.api(&format!("repos/{COPY}/actions/runs/{run}"));
        (state["status"] == "completed").then(|| JobState {
            id: String::new(),
            done: true,
            conclusion: word(&state, "conclusion"),
            steps: vec![],
        })
    }

    fn log(&mut self, job: &str) -> String {
        if job.is_empty() {
            return String::new();
        }
        let text = self
            .github
            .get(
                HOST,
                &format!("repos/{COPY}/actions/jobs/{job}/logs"),
                LOG_WAIT,
            )
            .unwrap_or_default();
        let _ = fs::write(self.log.with_extension("out"), &text);
        text
    }

    fn cancel(&mut self, run: &str) {
        let _ = self.github.write(
            HOST,
            Method::POST,
            &format!("repos/{COPY}/actions/runs/{run}/cancel"),
            None,
            ASK,
        );
    }

    fn stopped(&mut self) -> bool {
        Signals::seen() != 0
    }

    fn pause(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }

    fn now(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    fn say(&mut self, line: &str) {
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log);
        let _ = file.and_then(|mut file| writeln!(file, "{line}"));
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let lane = std::env::var("LANE").unwrap_or_default();
    match args {
        [folder, tests] if !tests.trim().is_empty() => {
            let folder = resolved(folder);
            let name = named(SESSION_PREFIX, &lane, &folder);
            let log = log_path(tools, &name);
            awaited_as(
                &mut InMux {
                    mux: mux(tools),
                    name,
                    lane,
                    folder,
                    log,
                    command: "windows-test".to_string(),
                    rest: vec![tests.clone()],
                },
                "Windows",
            )
        }
        [folder, tests, here, log] if here == "--here" => {
            run_here(tools, &resolved(folder), &lane, tests, PathBuf::from(log))
        }
        _ => {
            eprintln!("usage: prw-dev run windows-test <worktree> '<nextest filter>'");
            2
        }
    }
}

fn run_here(tools: &Path, folder: &Path, lane: &str, tests: &str, log: PathBuf) -> i32 {
    Signals::trap();
    let _ = log.parent().map(fs::create_dir_all);
    let mut world = Real {
        folder: folder.to_path_buf(),
        tools: tools.to_path_buf(),
        github: Github::new(),
        log,
    };
    let last = windows_test(&mut world, lane, folder, tests);
    match Signals::seen() {
        0 if last == "Windows: green" => 0,
        0 => 1,
        signal => 128 + signal,
    }
}
