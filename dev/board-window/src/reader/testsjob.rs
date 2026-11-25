// The tests job (the read in Rust, part 9): `prw-dev run tests` runs no suite: on each new release tag the bundled files' and
// SonarQube's looks; the release cut runs the suite (tag `main <sha7>`). What the window draws of it: its state (running, idle, passed, failed, paused, or
// off when its process does not run), the release it ran last, the result (passed or failed), the failed tests (name, the
// first line of the error, queued as a bug item or already queued) and the SonarQube note. From state/tests-job.json, its lines in
// queue.log (jobs.rs) and the process table. A tests-job.json that is no JSON, or says a state the window has no word for, is an
// error shown red; a field missing is the job's own default, not red. It was block() in devboard/hooks/reader/testsjob.ts.
use super::flight::hm;
use super::holds::iso;
use super::jobs::{newer, suite_minutes, tests_run, walk, Ran, Run};
use super::procs::{runs, Proc};
use super::when::When;
use super::{text, Kept};
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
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
/// SonarQube note ("" for none); and what /progress says besides (the read in Rust, part 14): the run's kind, its minutes, how
/// long the full suite usually takes and when it ends, since when it runs, when the last run ended, how many tests it ran and
/// passed on the rerun (flaky), the rerun and the failures so far of the suite that runs, whether the job stopped during a
/// run, and a newer release it has not tested
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestsJob {
    /// Seconds since 1970: when the last run ended (none while none has)
    #[serde(default)]
    pub ended: Option<i64>,
    pub state: JobState,
    pub tag: String,
    pub result: Option<Outcome>,
    pub failed: Vec<FailedTest>,
    /// Only page tests failed (they are parked, the release went): the failed tests are those
    #[serde(default)]
    pub pages: bool,
    pub sonar: String,
    /// "changed" (the changed files' tests), "nightly" (the full suite), or "" when it does not say
    #[serde(default)]
    pub kind: String,
    /// Minutes the running suite has run, or the last run took
    #[serde(default)]
    pub minutes: Option<u64>,
    /// Minutes the full suite usually takes; none for a changed run or with no full suite in the log
    #[serde(default)]
    pub expected: Option<u64>,
    /// "HH:MM": when the running suite is expected to end
    #[serde(default)]
    pub ends: String,
    /// "HH:MM": when the running suite began
    #[serde(default)]
    pub since: String,
    /// When the last run ended, in words ("14:05", "yesterday 02:14")
    #[serde(default)]
    pub at: String,
    /// How many tests the run ran
    #[serde(default)]
    pub tests: Option<u64>,
    /// How many tests failed in the suite and passed on the rerun
    #[serde(default)]
    pub flaky: usize,
    /// How many failed tests the rerun that runs now has
    #[serde(default)]
    pub rerunning: Option<usize>,
    /// How many tests the suite that runs now has failed so far
    #[serde(default)]
    pub failing_now: usize,
    /// The job's process is gone while a suite was running
    #[serde(default)]
    pub stopped: bool,
    /// A release newer than the one it tests ("" for none)
    #[serde(default)]
    pub next: String,
}

impl TestsJob {
    /// How many of the failed tests this run queued as bug items (those already queued are not counted)
    pub fn queued(&self) -> usize {
        self.failed
            .iter()
            .filter(|f| f.queued == Queued::Yes)
            .count()
    }
}

/// The state the file says, none when it says none; an error for a word the window has no word for
fn state_of(word: &str) -> Result<Option<JobState>, Error> {
    Ok(Some(match word {
        "" => return Ok(None),
        "running" => JobState::Running,
        "idle" => JobState::Idle,
        "passed" => JobState::Passed,
        "failed" => JobState::Failed,
        "paused" => JobState::Paused,
        "off" => JobState::Off,
        other => {
            return Err(Error::Unread(format!(
                "{FILE}: state \"{other}\" is not running, idle, passed, failed, paused or off"
            )))
        }
    }))
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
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
    let queued: BTreeSet<String> = Some(strings(file, "queued"))
        .filter(|q| !q.is_empty())
        .or_else(|| run.map(|r| r.queued.clone()))
        .unwrap_or_default()
        .into_iter()
        .collect();
    let already: Vec<String> = run.map(|r| r.already.clone()).unwrap_or_default();
    let mut names: Vec<String> = vec![];
    for t in strings(file, "failed")
        .into_iter()
        .chain(run.iter().flat_map(|r| r.queued.clone()))
        .chain(already.clone())
    {
        if !names.contains(&t) {
            names.push(t);
        }
    }
    let error = |t: &str| {
        run.and_then(|r| r.errors.get(t))
            .cloned()
            .unwrap_or_default()
    };
    let how = |t: &String| {
        if queued.contains(t) {
            Queued::Yes
        } else if already.contains(t) {
            Queued::Already
        } else {
            Queued::No
        }
    };
    names
        .iter()
        .map(|t| FailedTest {
            test: t.clone(),
            error: error(t),
            queued: how(t),
        })
        .collect()
}

/// What the read knows besides the files: the time, the newest release and what the suite that runs now has so far
pub struct Around<'a> {
    pub now: Timestamp,
    /// The newest release tag ("" for none)
    pub latest: &'a str,
    /// The tests the suite that runs now has failed so far, and the failed tests its rerun runs
    pub failing_now: usize,
    pub rerunning: Option<usize>,
}

/// The tests job from its state file, its lines in the log and the process table: `alive` is whether `prw-dev run tests` runs
pub fn read(
    kept: &mut Kept,
    state: &Path,
    log: &[String],
    table: &Result<Vec<Proc>, Error>,
) -> Result<TestsJob, Error> {
    read_from(kept, &state.join("tests-job.json"), log, table)
}

/// The same with the job's state file given (a check of a state names another)
pub fn read_from(
    kept: &mut Kept,
    path: &Path,
    log: &[String],
    table: &Result<Vec<Proc>, Error>,
) -> Result<TestsJob, Error> {
    read_at(
        kept,
        path,
        log,
        table,
        &Around {
            now: Timestamp::now(),
            latest: "",
            failing_now: 0,
            rerunning: None,
        },
    )
}

/// The same as of `around`: the time, the newest release and what the suite that runs now has so far
pub fn read_at(
    kept: &mut Kept,
    path: &Path,
    log: &[String],
    table: &Result<Vec<Proc>, Error>,
    around: &Around,
) -> Result<TestsJob, Error> {
    let alive = table
        .as_ref()
        .map_err(Error::again)?
        .iter()
        .any(|p| runs(&p.command, "tests"));
    let file = match kept.read(path) {
        None => Value::Null,
        Some(said) => serde_json::from_str::<Value>(&said)
            .map_err(|e| Error::Unread(format!("{FILE} is not JSON: {e}")))?,
    };
    if !file.is_null() && !file.is_object() {
        return Err(Error::Unread(format!("{FILE} is not a record")));
    }
    let given = state_of(&text(&file, "state"))?;
    let (runs, _) = walk(log);
    let tag = Some(text(&file, "tag"))
        .filter(|t| !t.is_empty())
        .or_else(|| runs.last().map(|r| r.tag.clone()))
        .unwrap_or_default();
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
    let last = &file["lastDone"];
    let kind = text(
        if matches!(
            said,
            Some(JobState::Running | JobState::Passed | JobState::Failed)
        ) {
            &file
        } else {
            last
        },
        "kind",
    );
    let kind = if kind == "changed" || kind == "nightly" {
        kind
    } else {
        String::new()
    };
    let changed = kind == "changed";
    let expected = if changed { None } else { suite_minutes(log) };
    let tests = if changed {
        run.and_then(|r| r.tests)
    } else {
        run.and_then(|r| r.tests)
            .filter(|t| *t != 0)
            .or_else(|| tests_run(log))
    };
    let flaky = run.map_or(0, |r| r.flaky);
    let next = if tag.starts_with('v') && newer(around.latest, &tag) {
        around.latest.to_string()
    } else {
        String::new()
    }; // `main <sha7>` has no newer tag
    let now = around.now;
    let at_of = |t: Timestamp| When::said(t, &now.to_zoned(TimeZone::system()));
    let base = TestsJob {
        state: JobState::Idle,
        tag: tag.clone(),
        result: None,
        failed: vec![],
        pages: false,
        sonar: sonar.clone(),
        kind,
        minutes: None,
        expected,
        ends: String::new(),
        since: String::new(),
        at: String::new(),
        ended: None,
        tests,
        flaky,
        rerunning: None,
        failing_now: 0,
        stopped: false,
        next,
    };
    if said == Some(JobState::Running) {
        let began = iso(&text(&file, "since")).or_else(|| run.and_then(|r| r.start));
        let mut job = TestsJob {
            state: if alive {
                JobState::Running
            } else {
                JobState::Off
            },
            rerunning: around.rerunning,
            failing_now: around.failing_now,
            stopped: !alive,
            ..base
        };
        if let Some(began) = began {
            job.minutes = Some(((now.as_second() - began.as_second()).max(0) / 60) as u64);
            job.since = hm(began);
            if let Some(exp) = job.expected {
                let end = began + SignedDuration::from_mins(exp as i64);
                job.ends = hm(end.max(now));
            }
        }
        return Ok(job);
    }
    // paused: it ran nothing, so it has no result and no release to name (lastDone is an older run)
    if said == Some(JobState::Paused) {
        return Ok(TestsJob {
            state: JobState::Paused,
            tag: String::new(),
            ..base
        });
    }
    let ran = |s: JobState| match s {
        JobState::Passed => "passed",
        JobState::Failed => "failed",
        _ => "",
    };
    let word = said
        .map(ran)
        .filter(|w| !w.is_empty())
        .map(String::from)
        .or_else(|| Some(text(last, "state")).filter(|w| !w.is_empty()))
        .or_else(|| {
            run.map(|r| match r.state {
                Ran::Passed => "passed".to_string(),
                Ran::Failed => "failed".to_string(),
                _ => String::new(),
            })
        });
    let result = word.as_deref().and_then(outcome);
    let failed = if result == Some(Outcome::Failed) {
        failed_tests(&file, run)
    } else {
        vec![]
    };
    let state = if alive {
        said.unwrap_or(JobState::Idle)
    } else {
        JobState::Off
    };
    let finished = matches!(said, Some(JobState::Passed | JobState::Failed));
    let ended =
        iso(&text(if finished { &file } else { last }, "at")).or_else(|| run.and_then(|r| r.end));
    let at = ended
        .filter(|_| result.is_some())
        .map_or(String::new(), at_of);
    let minutes = file["minutes"]
        .as_f64()
        .map(|m| m as u64)
        .or_else(|| run.and_then(|r| r.minutes));
    // idle and nothing done yet: no tag to show
    let tag = if result.is_none() { String::new() } else { tag };
    let pages = result == Some(Outcome::Failed) && file["pages"].as_bool() == Some(true);
    Ok(TestsJob {
        state,
        tag,
        result,
        failed,
        pages,
        minutes,
        at,
        ended: ended.filter(|_| result.is_some()).map(|t| t.as_second()),
        ..base
    })
}

/// What the suite the tests job runs now has so far, for /progress's Tests row: how many tests it has failed (its full run still
/// goes on: the failures in sessions/suite-<sha7>.log of the test checkout's commit), or how many failed tests its rerun runs
/// again. Nothing when the job runs no suite. `test` is the test checkout
pub fn live(
    tools: &Path,
    test: &Path,
    table: &[Proc],
    log: &[String],
) -> Result<(usize, Option<usize>), Error> {
    let jobs = super::procs::job_suites_in(table, test)?;
    let Some(job) = jobs.first() else {
        return Ok((0, None));
    };
    if walk(log).0.last().is_some_and(Run::rerunning) {
        let words = job
            .command
            .split_once("run.sh ")
            .map_or("", |(_, rest)| rest);
        return Ok((0, Some(words.split_whitespace().count())));
    }
    let sha = super::donegit::git(
        test,
        &["rev-parse", "--short", "HEAD"],
        "git rev-parse of the test checkout",
    )?;
    let text = std::fs::read_to_string(
        DevHome::of(&tools)
            .join("sessions")
            .join(format!("suite-{}.log", sha.trim())),
    )
    .unwrap_or_default();
    let root = format!("{}/", test.display());
    Ok((
        super::suitelog::failures(&text.lines().collect::<Vec<_>>(), &root).len(),
        None,
    ))
}

/// The newest release tag of the clone ("v1.106.2"), "" for none or when git cannot say
pub fn newest_release(repo: &Path) -> String {
    let tags =
        super::donegit::git(repo, &["tag", "--sort=-v:refname"], "git tag").unwrap_or_default();
    tags.lines()
        .find(|t| super::shipping::RELEASE.is_match(t))
        .unwrap_or("")
        .to_string()
}
