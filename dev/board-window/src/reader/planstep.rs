use super::items::same_title;
use super::lanes::{is_start, stamp_at};
use super::models;
use super::sessionlog::SessionLog;
use super::sessions::RunnerSession;
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use std::path::{Path, PathBuf};

const ITEM: &str = "-plan.txt.item";
const REUSES: &str = "reuses the plan";

#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Running {
        minutes: u64,
        seconds: u64,
        on: String,
    },
    Ended {
        from: Timestamp,
        to: Timestamp,
        on: String,
        sid: String,
        ready: bool,
        agy: bool,
        live: PathBuf,
    },
    Reused,
}

impl Plan {
    pub fn running(session: Option<&RunnerSession>, minutes: u64, seconds: u64) -> Plan {
        let on = session
            .and_then(|s| s.runs_on.as_ref().ok())
            .map_or(String::new(), |r| words(&r.model, &r.effort));
        Plan::Running {
            minutes,
            seconds,
            on,
        }
    }
}

fn words(model: &str, effort: &str) -> String {
    format!("{model} {effort}").trim().to_string()
}

pub(super) fn items_in(kept: &mut Kept, answers: &Path) -> Vec<String> {
    let listed = kept.listed.names(answers);
    let mut names: Vec<String> = listed
        .iter()
        .filter(|n| n.ends_with(ITEM) && !n.starts_with('.'))
        .cloned()
        .collect();
    names.sort();
    names
}

pub(super) fn lane_and_title(said: &str) -> Option<(&str, &str)> {
    let mut lines = said.lines().map(str::trim);
    Some((lines.next()?, lines.next()?))
}

fn beside(answer: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}{ext}", answer.display()))
}

fn last_said(kept: &mut Kept, file: &Path) -> String {
    kept.read(file)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

fn ran_on(kept: &mut Kept, answer: &Path) -> String {
    let source: Value = kept.json(&beside(answer, ".source")).unwrap_or_default();
    let live = models::name(&last_said(kept, &beside(answer, ".model")));
    let model = if live.is_empty() {
        source["model"].as_str().unwrap_or("")
    } else {
        models::without_big(&live)
    };
    words(model, source["effort"].as_str().unwrap_or(""))
}

fn ended(kept: &mut Kept, answer: &Path) -> Option<Plan> {
    let (from, to) = SessionLog::span(answer)?;
    let ready = kept
        .read(answer)
        .unwrap_or_default()
        .lines()
        .rfind(|l| {
            ["READY", "WAITING", "FAILED", "PARKED"]
                .iter()
                .any(|w| l.starts_with(w))
        })
        .is_some_and(|l| l.starts_with("READY"));
    let source: Value = kept.json(&beside(answer, ".source")).unwrap_or_default();
    let agy = source["source"].as_str() == Some("antigravity");
    let live_path = beside(answer, ".live");
    let live = if agy && live_path.is_file() {
        live_path
    } else {
        PathBuf::new()
    };
    Some(Plan::Ended {
        from,
        to,
        on: ran_on(kept, answer),
        sid: last_said(kept, &beside(answer, ".sid")),
        ready,
        agy,
        live,
    })
}

pub fn seen(
    kept: &mut Kept,
    tools: &Path,
    lines: &[String],
    lane: &str,
    item: &str,
) -> Option<Plan> {
    let start = lines.iter().rposition(|l| is_start(l));
    if lines[start.unwrap_or(0)..]
        .iter()
        .any(|l| l.contains(REUSES))
    {
        return Some(Plan::Reused);
    }
    let began = start.and_then(|i| stamp_at(&lines[i]));
    let answers = DevHome::of(tools).join("sessions");
    let answer = items_in(kept, &answers)
        .into_iter()
        .rev()
        .find_map(|name| {
            let said = kept.read(&answers.join(&name))?;
            let (its_lane, title) = lane_and_title(&said)?;
            let answer = answers.join(name.trim_end_matches(".item"));
            let in_time = began.is_none_or(|began| {
                SessionLog::span(&answer)
                    .is_some_and(|(from, _)| from + SignedDuration::from_secs(59) >= began)
            });
            (its_lane == lane && same_title(title, item) && in_time).then_some(answer)
        })?;
    ended(kept, &answer)
}
