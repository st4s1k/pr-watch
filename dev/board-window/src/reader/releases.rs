use super::boards::Boards;
use super::donegit::{git, kept_git, MAIN};
use super::holds::iso;
use super::items::Listed;
use super::jobs::{Ran, Run};
use super::kept::save;
use super::lanes::{stamp_at, stamped, text as log_text};
use super::parked::ParkedRow;
use super::procs::Proc;
use super::queue::QueueRow;
use super::runners::releasing;
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::cmds::lanemark::LaneMark;
use crate::ship::freeze::Freeze;
use crate::ship::release::ReleaseCut;
use crate::ship::world::KIND;
use crate::Error;
use jiff::{Timestamp, Zoned};
use prw_ui::stepbar::Seg;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

const SHOWN: usize = 10;
const SKIP: [&str; 3] = ["Release ", "Skills: edits", "Merge "];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Made {
    PrWatch,
    Devboard,
    Ticketboard,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Release {
    pub made: Made,
    pub tag: String,
    pub at: i64,
    pub when: String,
    pub titles: Vec<String>,
    pub sha: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Released {
    pub rows: Vec<Release>,
    pub today: usize,
    #[serde(default)]
    pub bad: Vec<String>,
}

fn came_today(at: i64, now: &Zoned) -> bool {
    jiff::Timestamp::from_second(at)
        .is_ok_and(|t| t.to_zoned(now.time_zone().clone()).date() == now.date())
}

fn title(subject: &str) -> String {
    super::items::dots_off(subject.split(". ").next().unwrap_or(subject))
}

struct Subjects<'a> {
    git: &'a mut Kept,
    repo: &'a Path,
    file: std::path::PathBuf,
    kept: Arc<Map<String, Value>>,
    tags: Option<Result<BTreeMap<String, String>, Error>>,
    changed: bool,
}

impl Subjects<'_> {
    fn tags(&mut self) -> &Result<BTreeMap<String, String>, Error> {
        let (repo, kept) = (self.repo, &mut *self.git);
        self.tags.get_or_insert_with(|| {
            let refs = kept_git(
                kept,
                repo,
                MAIN,
                &[
                    "for-each-ref",
                    "refs/tags",
                    "--format=%(refname:short) %(objectname)",
                ],
                "git for-each-ref",
            )?;
            Ok(refs
                .lines()
                .filter_map(|l| l.split_once(' '))
                .map(|(tag, sha)| (tag.to_string(), sha.to_string()))
                .collect())
        })
    }

    fn of(&mut self, tag: &str) -> Result<Vec<String>, Error> {
        let Some(sha) = self
            .tags()
            .as_ref()
            .map_err(Error::again)?
            .get(tag)
            .cloned()
        else {
            return Ok(vec![]);
        };
        if let Some(Value::Array(kept)) = self.kept.get(&sha) {
            return Ok(kept
                .iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect());
        }
        let before = git(
            self.repo,
            &["describe", "--tags", "--abbrev=0", &format!("{tag}^")],
            "git describe",
        )?;
        let range = format!("{}..{tag}", before.trim());
        let log = git(
            self.repo,
            &[
                "log",
                "--first-parent",
                "--format=%s",
                &range,
                "--",
                ".",
                ":(exclude)dev",
                ":(exclude)plugins",
            ],
            "git log of the release",
        )?;
        let subjects: Vec<String> = log
            .lines()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        Arc::make_mut(&mut self.kept).insert(sha, Value::from(subjects.clone()));
        self.changed = true;
        Ok(subjects)
    }

    fn save(&self) {
        if self.changed {
            save(
                &self.file,
                &serde_json::to_string(&*self.kept).unwrap_or_default(),
            );
        }
    }
}

fn app(
    kept: &mut Kept,
    tools: &Path,
    log: &[String],
    now: &Zoned,
    bad: &mut Vec<String>,
) -> Vec<Release> {
    let mut lines: Vec<(i64, String)> = log
        .iter()
        .filter_map(|l| {
            Some((
                stamp_at(l)?.as_second(),
                l.split_once(" released ")?
                    .1
                    .split_whitespace()
                    .next()?
                    .to_string(),
            ))
        })
        .filter(|(_, tag)| tag.starts_with('v'))
        .collect();
    let today = lines.iter().filter(|(at, _)| came_today(*at, now)).count();
    lines.drain(..lines.len().saturating_sub(SHOWN.max(today)));
    let file = DevHome::of(tools).join("state/.progress-releases-2.json");
    let held = kept.parsed(&file).unwrap_or_default();
    let mut subjects = Subjects {
        git: kept,
        repo: tools.parent().unwrap_or(tools),
        file,
        kept: held,
        tags: None,
        changed: false,
    };
    let mut out = vec![];
    for (at, tag) in lines.into_iter().rev() {
        let shipped = subjects.of(&tag).unwrap_or_else(|why| {
            bad.push(format!("Released: {tag}: {why}"));
            vec![]
        });
        let titles = shipped
            .iter()
            .filter(|s| !SKIP.iter().any(|p| s.starts_with(p)))
            .map(|s| title(s))
            .collect();
        let when = jiff::Timestamp::from_second(at).map_or(String::new(), |t| When::said(t, now));
        out.push(Release {
            made: Made::PrWatch,
            tag,
            at,
            when,
            titles,
            sha: String::new(),
        });
    }
    subjects.save();
    out
}

pub fn since(
    tools: &Path,
    log: &[String],
    from: jiff::Timestamp,
    inclusive: bool,
    now: &Zoned,
) -> (Vec<Release>, Vec<String>) {
    let lines: Vec<(i64, String)> = log
        .iter()
        .filter_map(|l| {
            Some((
                stamp_at(l)?.as_second(),
                l.split_once(" released ")?
                    .1
                    .split_whitespace()
                    .next()?
                    .to_string(),
            ))
        })
        .filter(|(at, tag)| {
            tag.starts_with('v')
                && if inclusive {
                    *at >= from.as_second()
                } else {
                    *at > from.as_second()
                }
        })
        .collect();
    let file = DevHome::of(tools).join("state/.progress-releases-2.json");
    let mut own = Kept::default();
    let held = own.parsed(&file).unwrap_or_default();
    let mut subjects = Subjects {
        git: &mut own,
        repo: tools.parent().unwrap_or(tools),
        file,
        kept: held,
        tags: None,
        changed: false,
    };
    let (titled, mut bad, mut out) = (lines.len().saturating_sub(3), vec![], vec![]);
    for (n, (at, tag)) in lines.into_iter().enumerate() {
        let shipped = if n < titled {
            vec![]
        } else {
            subjects.of(&tag).unwrap_or_else(|why| {
                bad.push(format!("{tag}: {why}"));
                vec![]
            })
        };
        let titles = shipped
            .iter()
            .filter(|s| !SKIP.iter().any(|p| s.starts_with(p)))
            .map(|s| title(s))
            .collect();
        let when = jiff::Timestamp::from_second(at).map_or(String::new(), |t| When::said(t, now));
        out.push(Release {
            made: Made::PrWatch,
            tag,
            at,
            when,
            titles,
            sha: String::new(),
        });
    }
    subjects.save();
    (out, bad)
}

pub fn read(kept: &mut Kept, tools: &Path, log: &[String], now: &Zoned) -> Released {
    let mut bad = vec![];
    let mut all = app(kept, tools, log, now, &mut bad);
    all.extend(Boards { tools, now }.read(kept, &mut bad));
    all.sort_by_key(|r| Reverse(r.at));
    let today = all.iter().filter(|r| came_today(r.at, now)).count();
    all.truncate(SHOWN.max(today));
    Released {
        rows: all,
        today,
        bad,
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BlockerState {
    Building,
    Queued,
    Parked,
}

impl BlockerState {
    pub fn word(self) -> &'static str {
        match self {
            BlockerState::Building => "building",
            BlockerState::Queued => "queued",
            BlockerState::Parked => "parked",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Blocker {
    pub id: String,
    pub title: String,
    pub state: BlockerState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutStop {
    Failed {
        tag: String,
        log: String,
    },
    ScanStopped {
        tag: String,
        said: String,
        log: String,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct NextRelease {
    pub latest_tag: String,
    pub next_tag: String,
    pub changes: Vec<String>,
    pub bugs: Vec<Blocker>,
    pub suite_blockers: Vec<Blocker>,
    pub suite_running: Option<u64>,
    pub suite_passed: bool,
    pub cutting_minutes: Option<u64>,
    pub failed_log: Option<String>,
    pub scan_stopped: Option<String>,
    pub goes_out_by: Option<i64>,
}

impl NextRelease {
    pub fn is_up_to_date(&self) -> bool {
        self.changes.is_empty() && self.cutting_minutes.is_none()
    }

    pub fn has_content(&self) -> bool {
        !self.latest_tag.is_empty() || !self.changes.is_empty() || self.cutting_minutes.is_some()
    }

    pub fn steps(&self) -> [Seg; 4] {
        let changes = if self.is_up_to_date() {
            Seg::Wait
        } else {
            Seg::Done
        };
        let stopped = self.failed_log.is_some() || self.scan_stopped.is_some();
        let bugs = if self.cutting_minutes.is_some() || stopped {
            Seg::Done
        } else if !self.bugs.is_empty() {
            Seg::Held
        } else {
            Seg::Done
        };
        let suite = if self.cutting_minutes.is_some() || stopped {
            Seg::Done
        } else if !self.suite_blockers.is_empty() {
            Seg::Held
        } else if self.suite_running.is_some() {
            Seg::Now
        } else if self.bugs.is_empty() && self.suite_passed {
            Seg::Done
        } else {
            Seg::Wait
        };
        let publish = if self.cutting_minutes.is_some() {
            Seg::Now
        } else if stopped {
            Seg::Held
        } else {
            Seg::Wait
        };
        [changes, bugs, suite, publish]
    }

    pub fn wait_end_line(&self, now: &Zoned) -> Option<String> {
        let end = Timestamp::from_second(self.goes_out_by?).ok()?;
        Some(if end <= now.timestamp() {
            "The release goes out at the next look".into()
        } else {
            let end = When::day_and_hm(end, now);
            format!("The release goes out at {end} at the latest")
        })
    }

    pub fn unreleased_titles(changelog: &str) -> Vec<String> {
        let mut sections = changelog.lines().skip_while(|l| !l.starts_with("## "));
        if !sections
            .next()
            .is_some_and(|top| top.starts_with("## Unreleased"))
        {
            return vec![];
        }
        sections
            .take_while(|l| !l.starts_with("## "))
            .filter_map(|l| l.strip_prefix("### "))
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect()
    }

    pub fn cut_stop(log: &[String]) -> Option<CutStop> {
        for line in log.iter().rev() {
            let words = if stamped(line) {
                log_text(line)
            } else {
                line.as_str()
            };
            let trimmed = words.trim_start();
            if trimmed.starts_with("released ")
                || trimmed.starts_with("release suite ")
                || trimmed.starts_with("resuming draft release ")
                || trimmed.starts_with("resumed Release cut")
            {
                return None;
            }
            if let Some(rest) = trimmed.strip_prefix("release ") {
                if let Some((tag, after)) = rest.split_once(" stopped by the scan of its files: ") {
                    if let Some((said, log_after)) = after.rsplit_once(" (see ") {
                        if let Some(path) = log_after.trim_end().strip_suffix(')') {
                            return Some(CutStop::ScanStopped {
                                tag: tag.trim().to_string(),
                                said: said.trim().to_string(),
                                log: path.trim().to_string(),
                            });
                        }
                    }
                }
                if let Some((tag, after)) = rest.split_once(" failed (see ") {
                    if let Some(path) = after.trim_end().strip_suffix(')') {
                        return Some(CutStop::Failed {
                            tag: tag.trim().to_string(),
                            log: path.trim().to_string(),
                        });
                    }
                }
            }
        }
        None
    }
}

pub struct NextInputs<'a> {
    pub tools: &'a Path,
    pub log: &'a [String],
    pub runs: &'a [Run],
    pub procs: &'a [Proc],
    pub queues: &'a [(&'static str, Listed<QueueRow>)],
    pub parked: &'a [(&'static str, Listed<ParkedRow>)],
    pub gate_holds: bool,
    pub now: Timestamp,
}

fn item_id(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or_default();
    name.strip_suffix(".json")
        .or_else(|| name.strip_suffix(".md"))
        .unwrap_or(name)
        .to_string()
}

fn freeze_ids(
    kept: &mut Kept,
    state: &Path,
    lane: &str,
    fallback_file: Option<&str>,
) -> Vec<String> {
    let primary = state.join(LaneMark::file_name(lane));
    let json = kept
        .json(&primary)
        .filter(|v| v.get("freeze").and_then(Value::as_array).is_some())
        .or_else(|| fallback_file.and_then(|f| kept.json(&state.join(f))));
    json.and_then(|v| v.get("freeze").and_then(Value::as_array).cloned())
        .map(|arr| {
            arr.into_iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn resolve_blockers(
    ids: &[String],
    lane_key: &str,
    queues: &[(&'static str, Listed<QueueRow>)],
    parked: &[(&'static str, Listed<ParkedRow>)],
) -> Vec<Blocker> {
    let q_rows = queues
        .iter()
        .find(|(k, _)| *k == lane_key)
        .map_or(&[][..], |(_, l)| l.rows.as_slice());
    let p_rows = parked
        .iter()
        .find(|(k, _)| *k == lane_key)
        .map_or(&[][..], |(_, l)| l.rows.as_slice());
    let mut out = vec![];
    for id in ids {
        if let Some(row) = q_rows.iter().find(|r| r.id == *id) {
            let state = if row.building {
                BlockerState::Building
            } else {
                BlockerState::Queued
            };
            out.push(Blocker {
                id: id.clone(),
                title: row.title.clone(),
                state,
            });
        } else if let Some(row) = p_rows.iter().find(|r| item_id(&r.file) == *id) {
            out.push(Blocker {
                id: id.clone(),
                title: row.title.clone(),
                state: BlockerState::Parked,
            });
        }
    }
    out
}

pub fn newest_release(kept: &mut Kept, repo: &Path) -> String {
    let tags = kept_git(
        kept,
        repo,
        MAIN,
        &["tag", "--merged", "origin/main", "--sort=-v:refname"],
        "git tag",
    )
    .or_else(|_| {
        git(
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

fn tag_at(kept: &mut Kept, repo: &Path, tag: &str) -> Option<i64> {
    if tag.is_empty() {
        return None;
    }
    let args = ["log", "-1", "--format=%ct", tag];
    let said = kept_git(kept, repo, MAIN, &args, "git log").ok()?;
    said.trim().parse().ok()
}

fn elapsed_minutes(began: Option<Timestamp>, now: Timestamp) -> u64 {
    began.map_or(0, |at| {
        ((now.as_second() - at.as_second()).max(0) / 60).cast_unsigned()
    })
}

fn suite_status(
    kept: &mut Kept,
    state: &Path,
    runs: &[Run],
    now: Timestamp,
) -> (Option<u64>, bool) {
    let file = kept.json(&state.join("tests-job.json"));
    let state_word = file
        .as_ref()
        .and_then(|v| v.get("state").and_then(Value::as_str))
        .unwrap_or("");
    let last_run = runs.last();
    if state_word == "running" {
        let since = file
            .as_ref()
            .and_then(|v| v.get("since").and_then(Value::as_str))
            .and_then(iso)
            .or_else(|| last_run.and_then(|r| r.start));
        return (Some(elapsed_minutes(since, now)), false);
    }
    if state_word.is_empty() && last_run.is_some_and(|r| r.is_open() && r.state == Ran::Running) {
        return (
            Some(elapsed_minutes(last_run.and_then(|r| r.start), now)),
            false,
        );
    }
    let passed = state_word == "passed"
        || (state_word != "failed"
            && last_run.is_some_and(|r| !r.is_open() && r.state == Ran::Passed));
    (None, passed)
}

pub fn read_next(kept: &mut Kept, inputs: &NextInputs<'_>) -> NextRelease {
    let repo = inputs.tools.parent().unwrap_or(inputs.tools);
    let state = DevHome::of(inputs.tools).join("state");
    let latest_tag = newest_release(kept, repo);
    let changelog = kept.read(&repo.join("CHANGELOG.md")).unwrap_or_default();
    let changes = NextRelease::unreleased_titles(&changelog);
    let kind_left = kept
        .read(&state.join(KIND))
        .unwrap_or_default()
        .trim()
        .to_string();
    let mut next_tag = if changes.is_empty() {
        String::new()
    } else {
        ReleaseCut::next_version(&latest_tag, &changelog, &kind_left)
    };
    let bug_ids = freeze_ids(kept, &state, "bugs", None);
    let bugs = resolve_blockers(&bug_ids, "bugs", inputs.queues, inputs.parked);
    let goes_out_by = if bugs.is_empty() {
        None
    } else {
        tag_at(kept, repo, &latest_tag).map(|at| Freeze::wait_end(at, inputs.gate_holds))
    };
    let suite_ids = freeze_ids(kept, &state, "tests", Some("lane-suite.json"));
    let suite_blockers = resolve_blockers(&suite_ids, "testfix", inputs.queues, inputs.parked);
    let (suite_running, suite_passed) = suite_status(kept, &state, inputs.runs, inputs.now);
    let empty: HashSet<String> = HashSet::new();
    let cutting = releasing(inputs.procs, &empty, false, &empty);
    let cutting_minutes = cutting.as_ref().map(|r| r.minutes);
    if let Some(rel) = &cutting {
        next_tag.clone_from(&rel.version);
    }
    let (failed_log, scan_stopped) = if cutting_minutes.is_some() {
        (None, None)
    } else {
        match NextRelease::cut_stop(inputs.log) {
            Some(CutStop::Failed { tag, log }) if next_tag.is_empty() || tag == next_tag => {
                (Some(log), None)
            }
            Some(CutStop::ScanStopped { tag, said, log })
                if next_tag.is_empty() || tag == next_tag =>
            {
                (Some(log), Some(said))
            }
            _ => (None, None),
        }
    };
    NextRelease {
        latest_tag,
        next_tag,
        changes,
        bugs,
        suite_blockers,
        suite_running,
        suite_passed,
        cutting_minutes,
        failed_log,
        scan_stopped,
        goes_out_by,
    }
}
