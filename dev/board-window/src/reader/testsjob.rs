// The tests job (the read in Rust, part 9): `run-queue.sh tests`, on each new release tag beside the builds, the tests of its
// changed files, once a night the full suite. What the window draws of it: its state (running, idle, passed, failed, paused, or
// off when its process does not run), the release it ran last, the result (passed or failed), the failed tests (name, the
// first line of the error, queued as a bug item or already queued) and the SonarQube note. From state/tests-job.json, its lines in
// queue.log (jobs.rs) and the process table. A tests-job.json that is no JSON, or says a state the window has no word for, is an
// error shown red; a field missing is the job's own default, not red. Twin of block() in devboard/hooks/reader/testsjob.ts,
// which /progress and the runner's watchdog still use (parts 14 and 15 take the rest: its minutes, ends, rerunning, kind, flaky
// tests and the next release): the job's log patterns and rules live twice, and a change goes in both.
use super::jobs::{walk, Ran, Run};
use super::procs::Proc;
use super::{text, Kept};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const FILE: &str = "state/tests-job.json";

/// What the job does
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum JobState {
    Running,
    Idle,
    Passed,
    Failed,
    Paused,
    Off,
}

/// How a run ended
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Passed,
    Failed,
}

/// Whether a failed test was queued as a bug item by this run, was already queued, or was not queued
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Queued {
    Yes,
    Already,
    No,
}

/// A test that failed: its name, the first line of its error ("" when the log has none), and whether it was queued
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FailedTest {
    pub test: String,
    pub error: String,
    pub queued: Queued,
}

/// The tests job: its state, the release it ran last ("" before a run ended), how that run ended, the tests that failed and the
/// SonarQube note ("" for none)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestsJob {
    pub state: JobState,
    pub tag: String,
    pub result: Option<Outcome>,
    pub failed: Vec<FailedTest>,
    pub sonar: String,
}

impl TestsJob {
    /// How many of the failed tests this run queued as bug items (those already queued are not counted)
    pub fn queued(&self) -> usize {
        self.failed.iter().filter(|f| f.queued == Queued::Yes).count()
    }
}

/// The state the file says, none when it says none; an error for a word the window has no word for
fn state_of(word: &str) -> Result<Option<JobState>, String> {
    Ok(Some(match word {
        "" => return Ok(None),
        "running" => JobState::Running,
        "idle" => JobState::Idle,
        "passed" => JobState::Passed,
        "failed" => JobState::Failed,
        "paused" => JobState::Paused,
        "off" => JobState::Off,
        other => return Err(format!("{FILE}: state \"{other}\" is not running, idle, passed, failed, paused or off")),
    }))
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
}

fn outcome(word: &str) -> Option<Outcome> {
    match word {
        "passed" => Some(Outcome::Passed),
        "failed" => Some(Outcome::Failed),
        _ => None,
    }
}

/// The tests that failed on the run: the file's, then those it queued, then those already queued; each once, in that order
fn failed_tests(file: &Value, run: Option<&Run>) -> Vec<FailedTest> {
    let queued: BTreeSet<String> = Some(strings(file, "queued")).filter(|q| !q.is_empty()).or_else(|| run.map(|r| r.queued.clone())).unwrap_or_default().into_iter().collect();
    let already: Vec<String> = run.map(|r| r.already.clone()).unwrap_or_default();
    let mut names: Vec<String> = vec![];
    for t in strings(file, "failed").into_iter().chain(run.iter().flat_map(|r| r.queued.clone())).chain(already.clone()) {
        if !names.contains(&t) {
            names.push(t);
        }
    }
    let error = |t: &str| run.and_then(|r| r.errors.get(t)).cloned().unwrap_or_default();
    let how = |t: &String| if queued.contains(t) { Queued::Yes } else if already.contains(t) { Queued::Already } else { Queued::No };
    names.iter().map(|t| FailedTest { test: t.clone(), error: error(t), queued: how(t) }).collect()
}

/// The tests job from its state file, its lines in the log and the process table: `alive` is whether `run-queue.sh tests` runs
pub fn read(kept: &mut Kept, state: &Path, log: &[String], table: &Result<Vec<Proc>, String>) -> Result<TestsJob, String> {
    let alive = table.as_ref().map_err(String::clone)?.iter().any(|p| p.command.contains("run-queue.sh tests"));
    let file = match kept.read(&state.join("tests-job.json")) {
        None => Value::Null,
        Some(said) => serde_json::from_str::<Value>(&said).map_err(|e| format!("{FILE} is not JSON: {e}"))?,
    };
    if !file.is_null() && !file.is_object() {
        return Err(format!("{FILE} is not a record"));
    }
    let given = state_of(&text(&file, "state"))?;
    let (runs, _) = walk(log);
    let tag = Some(text(&file, "tag")).filter(|t| !t.is_empty()).or_else(|| runs.last().map(|r| r.tag.clone())).unwrap_or_default();
    let run = runs.iter().rev().find(|r| !tag.is_empty() && r.tag == tag);
    let said = given.or_else(|| {
        run.map(|r| match r.state {
            Ran::Running => JobState::Running,
            Ran::Idle => JobState::Idle,
            Ran::Passed => JobState::Passed,
            Ran::Failed => JobState::Failed,
        })
    });
    let sonar = text(&file, "sonar");
    if said == Some(JobState::Running) {
        let state = if alive { JobState::Running } else { JobState::Off };
        return Ok(TestsJob { state, tag, result: None, failed: vec![], sonar });
    }
    let last = &file["lastDone"];
    let ran = |s: JobState| match s {
        JobState::Passed => "passed",
        JobState::Failed => "failed",
        _ => "",
    };
    let word = said.map(ran).filter(|w| !w.is_empty()).map(String::from).or_else(|| Some(text(last, "state")).filter(|w| !w.is_empty())).or_else(|| {
        run.map(|r| match r.state {
            Ran::Passed => "passed".to_string(),
            Ran::Failed => "failed".to_string(),
            _ => String::new(),
        })
    });
    let result = word.as_deref().and_then(outcome);
    let failed = if result == Some(Outcome::Failed) { failed_tests(&file, run) } else { vec![] };
    let state = if alive { said.unwrap_or(JobState::Idle) } else { JobState::Off };
    // idle and nothing done yet: no tag to show
    let tag = if result.is_none() { String::new() } else { tag };
    Ok(TestsJob { state, tag, result, failed, sonar })
}
