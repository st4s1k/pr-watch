// What a runner ships (the read in Rust, part 5): the item handed to its check, from the runner's own lines in queue.log, and
// for each of its check, push and release whether it waits, runs, is done or failed; its version and the commit pushed.
// Git gives the title, the tag that holds the pushed commit, and whether a build changed only BUILDING.md. It was shipping()
// in devboard/hooks/reader/shipping.ts.
use super::donegit::git;
use super::lanes::stamp_at;
use super::runners::Releasing;
use super::ship::ShipTimes;
use crate::Error;
use jiff::Timestamp;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;

/// A step of shipping: it waits, runs, is done, failed or held (the Tools lane's Merge and Live wait for a pass, not for a
/// turn)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum StageState {
    Waits,
    Running,
    Done,
    Failed,
    Held,
}

/// The item handed to its check: its commit and title, the three steps, the release's version, the commit as pushed
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Ship {
    pub commit: String,
    pub title: String,
    pub check: StageState,
    pub push: StageState,
    pub release: StageState,
    pub version: String,
    /// The hash it went to main as, once pushed
    #[serde(default)]
    pub pushed: Option<String>,
    /// The build changed nothing to ship (BUILDING.md only)
    #[serde(default)]
    pub nothing: bool,
    /// The version it already shipped in, for a build that changed nothing to ship
    #[serde(default)]
    pub shipped_in: Option<String>,
    /// It goes out with the next release
    #[serde(default)]
    pub later: bool,
    /// The runner parked it
    #[serde(default)]
    pub parked: bool,
    /// The log line of its check, as written (stamp and all): what the check said last, for the card's words
    #[serde(default)]
    pub checked: String,
    /// The step a running check is on: scripts, cargo, tests, or "" between steps
    #[serde(default)]
    pub step: String,
    /// How long its ship has run, seconds, while one runs
    #[serde(default)]
    pub secs: Option<u64>,
    /// The release being cut for it now
    #[serde(default)]
    pub cut: Option<Releasing>,
}

impl Ship {
    /// Whether it is on its way: not parked, and not all three steps done
    pub fn shipping(&self) -> bool {
        !self.parked
            && !(self.check == StageState::Done
                && self.push == StageState::Done
                && self.release == StageState::Done)
    }

    /// A ship with its check in `check` and the rest waiting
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
        }
    }
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

pub(crate) static CHECKED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"  (\w{7}) (?:parses|does not parse|(?:passes|fails) test_docs)|  (?:suite|quick checks) (\w{7})",
    )
});
static PUSH_AGAIN: LazyLock<Regex> = LazyLock::new(|| re(r"  push failed \(GitHub"));
static PUSH_FAILED: LazyLock<Regex> =
    LazyLock::new(|| re(r"main moved under|  park: the push failed"));
static RELEASED: LazyLock<Regex> =
    LazyLock::new(|| re(r"  released (v\S+)|  release (v\S+) failed"));
static NOTHING: LazyLock<Regex> = LazyLock::new(|| re(r"  nothing to release"));
static PARKED: LazyLock<Regex> = LazyLock::new(|| re(r#"  parked ""#));
static ALREADY: LazyLock<Regex> = LazyLock::new(|| re(r"already shipped in (v\d+\.\d+\.\d+)"));
pub(crate) static RELEASE: LazyLock<Regex> = LazyLock::new(|| re(r"^v\d+\.\d+\.\d+$"));

/// A commit's title: its subject before the first ". ", closing full stops off
pub(crate) fn title(subject: &str) -> String {
    subject
        .trim()
        .split(". ")
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_string()
}

/// A ship that runs (prw-dev run ship <sha>): its commit, for how long, its pid
pub type ShipRun = (String, u64, String);

/// A ship that runs and wrote no line yet: its check runs since it started
fn checking(repo: &Path, run: &ShipRun) -> Result<Ship, Error> {
    let subject = git(
        repo,
        &["log", "-1", "--format=%s", &run.0],
        "git log of the commit being shipped",
    )?;
    let commit = run.0.chars().take(7).collect();
    Ok(Ship {
        step: "scripts".into(),
        secs: Some(run.1),
        ..Ship::begun(commit, title(&subject), StageState::Running)
    })
}

/// The step a running check is on, from the last of its step lines: cargo, the cargo lock wait, the changed files' tests, or between steps ("")
fn step_of(rest: &[String], sha: &str) -> String {
    let step = re(&format!(
        "  {} (?:runs|passes|fails|parses|waits)",
        regex::escape(sha)
    ));
    let Some(line) = rest.iter().rev().find(|l| step.is_match(l)) else {
        return String::new();
    };
    if line.contains(" waits for the cargo lock") {
        "lock".into()
    } else if line.contains(" runs cargo") {
        "cargo".into()
    } else if line.contains("runs its changed files' tests") {
        "tests".into()
    } else {
        String::new()
    }
}

/// Whether the commit changed BUILDING.md (WORK.md, as it was called) and nothing else (nothing the app ships)
fn only_building_md(repo: &Path, sha: &str) -> Result<bool, Error> {
    let said = git(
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

/// The steps of the check as the lines after it say them
fn check_of(rest: &[String], sha: &str, running: bool) -> StageState {
    let has = |pattern: String| {
        let found = re(&pattern);
        rest.iter().any(|l| found.is_match(l))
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
        } // no ship runs: it stopped short of a push
    } else {
        StageState::Waits
    }
}

/// The item handed to its check last, from the runner's own lines (`lines`, its tag off): its check, push and release.
/// `release_now`: the release being cut now; `run`: the ship that runs now, if one does; `releases`: false for
/// the tests runner, whose push goes out with the next release; none when no item reached its check. A git call that fails
/// is an error: the commit it names is not there to read
pub fn read(
    repo: &Path,
    lines: &[String],
    release_now: Option<&Releasing>,
    run: Option<&ShipRun>,
    releases: bool,
    now: Timestamp,
) -> Result<Option<Ship>, Error> {
    let checked = lines.iter().rposition(|l| CHECKED.is_match(l));
    if let Some(run) = run {
        let began = now.as_millisecond() - i64::try_from(run.1).unwrap_or(0) * 1000;
        let older = |i: usize| {
            stamp_at(&lines[i]).map_or(0, |t| t.as_millisecond())
                < began.div_euclid(60_000) * 60_000
        };
        if checked.is_none_or(older) {
            return checking(repo, run).map(Some); // the last check in the log is an older one's
        }
    }
    let Some(at) = checked else { return Ok(None) };
    let found = CHECKED
        .captures(&lines[at])
        .and_then(|c| c.get(1).or(c.get(2)));
    let sha = found.map_or("", |m| m.as_str()).to_string();
    let rest = &lines[at..];
    let has = |re: &Regex| rest.iter().any(|l| re.is_match(l));
    let subject = git(
        repo,
        &["log", "-1", "--format=%s", &sha],
        "git log of the shipped commit",
    )?;
    let check = check_of(rest, &sha, run.is_some());
    let mut ship = Ship {
        checked: lines[at].trim_end().to_string(),
        secs: run.map(|r| r.1),
        ..Ship::begun(sha.clone(), title(&subject), check)
    };
    if check == StageState::Running {
        ship.step = step_of(rest, &sha);
    }
    let pushed = rest
        .iter()
        .find_map(|l| ShipTimes::pushed_sha(l))
        .map(String::from);
    if pushed.is_some() {
        (ship.push, ship.check) = (StageState::Done, StageState::Done);
    } else if has(&PUSH_AGAIN) {
        ship.push = StageState::Running;
    } else if has(&PUSH_FAILED) {
        ship.push = StageState::Failed;
    }
    match rest.iter().find_map(|l| RELEASED.captures(l)) {
        Some(c) => {
            (ship.release, ship.version) = match c.get(1) {
                Some(v) => (StageState::Done, v.as_str().to_string()),
                None => (StageState::Failed, c[2].to_string()),
            }
        }
        None => {
            if let (StageState::Done, Some(cut)) = (ship.push, release_now) {
                (ship.release, ship.version, ship.cut) =
                    (StageState::Running, cut.version.clone(), Some(cut.clone()));
            }
        }
    }
    ship.pushed.clone_from(&pushed); // on GitHub now: the board links its commit page
    if let Some(p) =
        pushed.filter(|_| matches!(ship.release, StageState::Failed | StageState::Waits))
    {
        // the other runner's release took it, or there is nothing to release (a test-only fix writes no changelog section)
        let tags = git(
            repo,
            &["tag", "--contains", &p, "--sort=v:refname"],
            "git tag of the pushed commit",
        )?;
        if let Some(tag) = tags.split_whitespace().find(|t| RELEASE.is_match(t)) {
            (ship.release, ship.version) = (StageState::Done, tag.to_string());
        } else if has(&NOTHING) && only_building_md(repo, &p)? {
            (ship.release, ship.nothing) = (StageState::Done, true);
            let said = git(
                repo,
                &["log", "-1", "--format=%s", &p],
                "git log of the pushed commit",
            )?;
            ship.shipped_in = ALREADY.captures(&said).map(|c| c[1].to_string());
        } else if !releases || has(&NOTHING) {
            (ship.release, ship.later) = (StageState::Waits, true);
        }
    }
    ship.parked = has(&PARKED);
    Ok(Some(ship))
}
