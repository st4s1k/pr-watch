use super::donegit::{commit_git, kept_git, subject_of, MAIN};
use super::lanes::{is_start, stamp_at};
use super::runners::Releasing;
use super::ship::ShipTimes;
use super::Kept;
use crate::Error;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum StageState {
    Waits,
    Running,
    Done,
    Failed,
    Held,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ship {
    pub commit: String,
    pub title: String,
    pub check: StageState,
    pub push: StageState,
    pub release: StageState,
    pub version: String,
    #[serde(default)]
    pub pushed: Option<String>,
    #[serde(default)]
    pub nothing: bool,
    #[serde(default)]
    pub shipped_in: Option<String>,
    #[serde(default)]
    pub later: bool,
    #[serde(default)]
    pub parked: bool,
    #[serde(default)]
    pub checked: String,
    #[serde(default)]
    pub step: String,
    #[serde(default)]
    pub secs: Option<u64>,
    #[serde(default)]
    pub cut: Option<Releasing>,
    #[serde(default)]
    pub wait: String,
}

impl Ship {
    pub fn shipping(&self) -> bool {
        !self.parked
            && (self.check != StageState::Done
                || self.push != StageState::Done
                || self.release != StageState::Done)
    }

    pub(crate) fn begun(commit: String, title: String, check: StageState) -> Ship {
        let waits = StageState::Waits;
        Ship {
            commit,
            title,
            check,
            push: waits,
            release: waits,
            version: String::new(),
            pushed: None,
            nothing: false,
            shipped_in: None,
            later: false,
            parked: false,
            checked: String::new(),
            step: String::new(),
            secs: None,
            cut: None,
            wait: String::new(),
        }
    }
}

pub(crate) const ITEM_CHANGED: &str = "its item changed since the build began";

pub(crate) static CHECKED: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(
        r"  (\w{7}) (?:parses|does not parse|(?:passes|fails) test_docs)|  (?:suite|quick checks) (\w{7})"
    )
});
static PUSH_AGAIN: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  push failed \(GitHub"));
static PUSH_FAILED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"main moved under|  park: the push failed"));
static RELEASED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  released (v\S+)|  release (v\S+) failed"));
static NOTHING: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"  nothing to release"));
static PARKED: LazyLock<&'static Regex> = LazyLock::new(|| lazy_regex::regex!(r#"  parked ""#));
static ALREADY: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"already shipped in (v\d+\.\d+\.\d+)"));
pub(crate) static RELEASE: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"^v\d+\.\d+\.\d+$"));

pub(crate) fn title(subject: &str) -> String {
    subject
        .trim()
        .split(". ")
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShipRun {
    pub sha: String,
    pub secs: u64,
    pub pid: String,
}

fn checking(kept: &mut Kept, repo: &Path, run: &ShipRun) -> Result<Ship, Error> {
    let subject = subject_of(kept, repo, &run.sha, "git log of the commit being shipped")?;
    let commit = run.sha.chars().take(7).collect();
    Ok(Ship {
        step: "scripts".into(),
        secs: Some(run.secs),
        ..Ship::begun(commit, title(&subject), StageState::Running)
    })
}

fn moved_to(line: &str, sha: &str) -> Option<String> {
    let (_, new) = line
        .split_once(&format!("  {sha} replayed over main: "))
        .or_else(|| line.split_once(&format!("  {sha} rebased onto main: ")))
        .or_else(|| line.split_once("  rebased on main: "))?;
    new.split_whitespace()
        .next()
        .map(|new| new.chars().take(7).collect())
}

fn followed(lines: &[String], at: usize, sha: &str) -> (String, usize) {
    let mut now = (sha.to_string(), at);
    while let Some((i, new)) = lines
        .iter()
        .enumerate()
        .skip(now.1 + 1)
        .take_while(|(_, l)| !is_start(l))
        .find_map(|(i, l)| Some((i, moved_to(l, &now.0)?)))
    {
        now = (new, i);
    }
    now
}

pub(crate) fn replayed_at(lines: &[String], commit: &str) -> Option<usize> {
    lines.iter().rposition(|l| {
        l.contains(&format!("replayed over main: {commit}"))
            || l.contains(&format!("rebased on main: {commit}"))
            || l.contains(&format!("rebased onto main: {commit}"))
    })
}

fn step_line<'a>(rest: &'a [String], sha: &str) -> Option<&'a String> {
    let step = Regex::new(&format!(
        "  {} (?:runs|passes|fails|parses|waits|pushes)",
        regex::escape(sha)
    ))
    .ok()?;
    rest.iter().rev().find(|l| step.is_match(l))
}

fn step_of(rest: &[String], sha: &str) -> String {
    let Some(line) = step_line(rest, sha) else {
        return String::new();
    };
    if let Some((_, rest)) = line.split_once(" waits, disk full") {
        format!("disk full{}", rest.split(':').next().unwrap_or_default())
    } else if line.contains(" waits for the cargo lock") {
        "lock".into()
    } else if line.contains(" waits for the merge train") {
        "train".into()
    } else if line.contains(" pushes to Linux CI") {
        "linux ci".into()
    } else if line.contains(" runs cargo") || line.contains(" runs quick checks") {
        "cargo".into()
    } else if line.contains("runs its changed files' tests") {
        "tests".into()
    } else {
        String::new()
    }
}

fn only_building_md(kept: &mut Kept, repo: &Path, sha: &str) -> Result<bool, Error> {
    let said = commit_git(
        kept,
        repo,
        &["show", "--name-only", "--format=", sha],
        "git show of the pushed commit",
    )?;
    let files: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .collect();
    Ok(!files.is_empty() && files.iter().all(|f| *f == "BUILDING.md" || *f == "WORK.md"))
}

fn check_of(rest: &[String], sha: &str, running: bool) -> StageState {
    let has = |pattern: String| {
        Regex::new(&pattern).is_ok_and(|found| rest.iter().any(|l| found.is_match(l)))
    };
    let sha = regex::escape(sha);
    let docs = if running { "" } else { "passes test_docs|" };
    let passed = format!(
        r"  ({sha} (?:{docs}passes its changed files' tests)|suite {sha}: ALL CHECKS PASSED|quick checks {sha}: ALL CHECKS PASSED|quick checks {sha} \(text)|  flaky: |  rerun passed"
    );
    let failed = format!(
        r"  ({sha} (?:does not parse|fails test_docs|fails cargo|fails its changed files' tests)|suite {sha}|quick checks {sha})"
    );
    if has(passed) {
        StageState::Done
    } else if has(failed) {
        StageState::Failed
    } else if has(format!(r"  {sha} (?:parses|passes test_docs)")) {
        if running {
            StageState::Running
        } else {
            StageState::Done
        }
    } else if running
        && has(format!(
            r"  {sha} (?:runs |pushes to Linux CI|waits for the merge train)"
        ))
    {
        StageState::Running
    } else {
        StageState::Waits
    }
}

fn release_wait(rest: &[String], sha: &str) -> String {
    let Some(line) = rest.iter().rev().find(|l| l.contains("  release waits")) else {
        return String::new();
    };
    if let Some((_, tail)) = line.split_once("  release waits for ") {
        if let Some(n) = tail.split_whitespace().next() {
            if tail.contains("tests-lane item") {
                let plural = if n == "1" { "" } else { "s" };
                return format!(
                    "release suite red on {sha} · waits for {n} tests item{plural} · the tests runner moves it"
                );
            }
        }
    }
    if let Some((_, tail)) = line.split_once(" is red: ") {
        return format!(
            "release suite red on {sha} · {} · the tests runner moves it",
            tail.trim()
        );
    }
    if line.contains("parked:") {
        return format!("release suite red on {sha} · parked · the maintainer decides");
    }
    let tail = line
        .split_once("  release waits")
        .map_or("", |(_, t)| t.trim().trim_start_matches(':').trim());
    if tail.is_empty() {
        format!("release suite red on {sha}")
    } else {
        format!("release suite red on {sha} · {tail}")
    }
}

pub fn read(
    kept: &mut Kept,
    repo: &Path,
    lines: &[String],
    release_now: Option<&Releasing>,
    run: Option<&ShipRun>,
    releases: bool,
    now: Timestamp,
) -> Result<Option<Ship>, Error> {
    let checked = lines.iter().rposition(|l| CHECKED.is_match(l));
    if let Some(run) = run {
        let began = now.as_millisecond() - i64::try_from(run.secs).unwrap_or(0) * 1000;
        let older = |i: usize| {
            stamp_at(&lines[i]).map_or(0, jiff::Timestamp::as_millisecond)
                < began.div_euclid(60_000) * 60_000
        };
        if checked.is_none_or(older) {
            return checking(kept, repo, run).map(Some);
        }
    }
    let Some(at) = checked else { return Ok(None) };
    let found = CHECKED
        .captures(&lines[at])
        .and_then(|c| c.get(1).or(c.get(2)));
    let sha = found.map_or("", |m| m.as_str()).to_string();
    let (sha, from) = followed(lines, at, &sha);
    let rest = &lines[from..];
    let checked_line = if from == at {
        lines[at].trim_end()
    } else {
        step_line(rest, &sha).map_or(lines[from].trim_end(), |l| l.trim_end())
    };
    let has = |re: &Regex| rest.iter().any(|l| re.is_match(l));
    let subject = subject_of(kept, repo, &sha, "git log of the shipped commit")?;
    let check = check_of(rest, &sha, run.is_some());
    let wait = if check == StageState::Failed {
        release_wait(rest, &sha)
    } else {
        String::new()
    };
    let mut ship = Ship {
        checked: checked_line.to_string(),
        secs: run.map(|r| r.secs),
        wait,
        ..Ship::begun(sha.clone(), title(&subject), check)
    };
    if check == StageState::Running {
        ship.step = step_of(rest, &sha);
    }
    let pushed = rest
        .iter()
        .find_map(|l| ShipTimes::pushed_sha(l))
        .or_else(|| {
            lines[..from]
                .iter()
                .rev()
                .take_while(|l| !is_start(l))
                .find_map(|l| ShipTimes::pushed_sha(l))
        })
        .map(String::from);
    if pushed.is_some() {
        ship.push = StageState::Done;
        if ship.wait.is_empty() {
            ship.check = StageState::Done;
        }
    } else if has(&PUSH_AGAIN) {
        ship.push = StageState::Running;
    } else if has(&PUSH_FAILED) {
        ship.push = StageState::Failed;
    }
    if pushed.is_some() {
        match rest.iter().find_map(|l| RELEASED.captures(l)) {
            Some(c) => {
                if let Some(version) = c.get(1) {
                    (ship.release, ship.version) = (StageState::Done, version.as_str().to_string());
                } else if let Some(failed) = c.get(2) {
                    (ship.release, ship.version) =
                        (StageState::Failed, failed.as_str().to_string());
                }
            }
            None => {
                if let Some(cut) = release_now {
                    (ship.release, ship.version, ship.cut) =
                        (StageState::Running, cut.version.clone(), Some(cut.clone()));
                }
            }
        }
    }
    ship.pushed.clone_from(&pushed);
    if let Some(p) =
        pushed.filter(|_| matches!(ship.release, StageState::Failed | StageState::Waits))
    {
        let tags = kept_git(
            kept,
            repo,
            MAIN,
            &["tag", "--contains", &p, "--sort=v:refname"],
            "git tag of the pushed commit",
        )?;
        if let Some(tag) = tags.split_whitespace().find(|t| RELEASE.is_match(t)) {
            (ship.release, ship.version) = (StageState::Done, tag.to_string());
        } else if has(&NOTHING) && only_building_md(kept, repo, &p)? {
            (ship.release, ship.nothing) = (StageState::Done, true);
            let said = subject_of(kept, repo, &p, "git log of the pushed commit")?;
            ship.shipped_in = ALREADY.captures(&said).map(|c| c[1].to_string());
        } else if !releases || has(&NOTHING) {
            (ship.release, ship.later) = (StageState::Waits, true);
        }
    }
    ship.parked = has(&PARKED);
    Ok(Some(ship))
}

#[cfg(test)]
#[path = "tests/shipping.rs"]
mod tests;
