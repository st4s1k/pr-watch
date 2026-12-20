use super::flight::hm;
use super::holds::iso;
use super::jobs::{newer, suite_minutes, tests_run, walk, Ran, Run};
use super::procs::{runs, Proc};
use super::when::When;
use super::{text, Kept};
use crate::cmds::devhome::DevHome;
use crate::whole::Whole;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const FILE: &str = "state/tests-job.json";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum JobState {
    Running,
    Idle,
    Passed,
    Failed,
    Paused,
    Off,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Passed,
    Failed,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Queued {
    Yes,
    Already,
    No,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FailedTest {
    pub test: String,
    pub error: String,
    pub queued: Queued,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestsJob {
    #[serde(default)]
    pub ended: Option<i64>,
    pub state: JobState,
    pub tag: String,
    pub result: Option<Outcome>,
    pub failed: Vec<FailedTest>,
    #[serde(default)]
    pub pages: bool,
    pub sonar: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub minutes: Option<u64>,
    #[serde(default)]
    pub expected: Option<u64>,
    #[serde(default)]
    pub ends: String,
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub tests: Option<u64>,
    #[serde(default)]
    pub flaky: usize,
    #[serde(default)]
    pub rerunning: Option<usize>,
    #[serde(default)]
    pub failing_now: usize,
    #[serde(default)]
    pub stopped: bool,
    #[serde(default)]
    pub next: String,
}

impl TestsJob {
    pub fn queued(&self) -> usize {
        self.failed
            .iter()
            .filter(|f| f.queued == Queued::Yes)
            .count()
    }
}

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

pub struct Around<'a> {
    pub now: Timestamp,
    pub latest: &'a str,
    pub failing_now: usize,
    pub rerunning: Option<usize>,
}

pub fn read(
    kept: &mut Kept,
    state: &Path,
    log: &[String],
    table: &Result<Vec<Proc>, Error>,
) -> Result<TestsJob, Error> {
    read_from(kept, &state.join("tests-job.json"), log, table)
}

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
    };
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
            job.minutes = Some(((now.as_second() - began.as_second()).max(0) / 60).cast_unsigned());
            job.since = hm(began);
            if let Some(exp) = job.expected {
                let end = began + SignedDuration::from_mins(exp.cast_signed());
                job.ends = hm(end.max(now));
            }
        }
        return Ok(job);
    }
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
        .map(Whole::unsigned)
        .or_else(|| run.and_then(|r| r.minutes));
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
        ended: ended
            .filter(|_| result.is_some())
            .map(jiff::Timestamp::as_second),
        ..base
    })
}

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
        DevHome::of(tools)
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

pub fn newest_release(repo: &Path) -> String {
    let tags = super::donegit::git(
        repo,
        &["tag", "--merged", "origin/main", "--sort=-v:refname"],
        "git tag",
    )
    .or_else(|_| {
        super::donegit::git(
            repo,
            &["tag", "--merged", "HEAD", "--sort=-v:refname"],
            "git tag",
        )
    })
    .unwrap_or_default();
    tags.lines()
        .find(|t| super::shipping::RELEASE.is_match(t))
        .unwrap_or("")
        .to_string()
}
