use super::hang::{hours_minutes, usually};
use super::planstep::Plan;
use super::prices::Prices;
use super::shipping::{Ship, StageState};
use super::stagelog::Opens;
use super::when::When;
use crate::ship::bugshold::BugsHold;
use crate::Error;
use jiff::Zoned;
use num_traits::ToPrimitive;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum StageName {
    Plan,
    Build,
    Check,
    Push,
    Release,
    Merge,
    Live,
}

impl StageName {
    pub fn word(self) -> &'static str {
        match self {
            StageName::Plan => "Plan",
            StageName::Build => "Build",
            StageName::Check => "Check",
            StageName::Push => "Push",
            StageName::Release => "Release",
            StageName::Merge => "Merge",
            StageName::Live => "Live",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stage {
    pub name: StageName,
    pub state: StageState,
    pub value: String,
    pub unit: String,
    pub detail: String,
    pub weight: f64,
    #[serde(default)]
    pub fraction: Option<f64>,
    #[serde(default)]
    pub step: String,
    #[serde(default)]
    pub stuck: bool,
    #[serde(default)]
    pub session: String,
    #[serde(default)]
    pub opens: Opens,
    #[serde(default)]
    pub agy: bool,
    #[serde(default)]
    pub live: std::path::PathBuf,
}

impl Stage {
    pub fn new(
        name: StageName,
        state: StageState,
        value: impl Into<String>,
        unit: impl Into<String>,
        detail: impl Into<String>,
        weight: f64,
    ) -> Stage {
        Stage {
            name,
            state,
            value: value.into(),
            unit: unit.into(),
            detail: detail.into(),
            weight,
            fraction: None,
            step: String::new(),
            stuck: false,
            session: String::new(),
            opens: Opens::default(),
            agy: false,
            live: std::path::PathBuf::new(),
        }
    }

    #[must_use]
    pub fn opens(self, opens: Opens) -> Stage {
        Stage { opens, ..self }
    }

    #[must_use]
    pub fn session(self, sid: &str) -> Stage {
        Stage {
            session: sid.into(),
            ..self
        }
    }

    #[must_use]
    pub fn ended_session(self, sid: &str, agy: bool, live: std::path::PathBuf) -> Stage {
        Stage {
            session: sid.into(),
            agy,
            live,
            ..self
        }
    }

    pub fn waits(name: StageName, detail: &str, weight: f64) -> Stage {
        Stage::new(name, StageState::Waits, "–", "", detail, weight)
    }

    #[must_use]
    pub fn fraction(self, fraction: f64) -> Stage {
        Stage {
            fraction: Some(fraction),
            ..self
        }
    }

    #[must_use]
    pub fn step(self, step: &str) -> Stage {
        Stage {
            step: step.into(),
            ..self
        }
    }

    #[must_use]
    pub fn stuck(self, ran: f64, usual: f64, watchdog: &str) -> Stage {
        let detail = format!("({}) · {watchdog}", usually(usual));
        Stage {
            state: StageState::Running,
            stuck: true,
            value: "stuck".into(),
            unit: hours_minutes(ran),
            detail,
            ..self
        }
    }
}

fn no_word(name: StageName, state: StageState) -> Error {
    Error::Unread(format!(
        "{}: no word for {}",
        name.word(),
        format!("{state:?}").to_lowercase()
    ))
}

pub fn built(minutes: Option<f64>, times: Option<(&str, &str)>) -> Stage {
    let (value, unit) = minutes.map_or(("✓".to_string(), ""), |m| (format!("{m}"), "min"));
    let span = times.map_or(String::new(), |(from, to)| format!("{from} – {to} · "));
    Stage::new(
        StageName::Build,
        StageState::Done,
        value,
        unit,
        format!("{span}ready"),
        minutes.filter(|m| *m != 0.0).unwrap_or(30.0),
    )
}

pub fn building(minutes: u64, seconds: u64, expected: f64, ready: &str) -> Stage {
    let fraction = (seconds.to_f64().unwrap_or_default() / (expected * 60.0)).min(0.95);
    Stage::new(
        StageName::Build,
        StageState::Running,
        minutes.to_string(),
        format!("of ~{expected} min"),
        format!("ready ~{ready}"),
        expected.max(minutes.to_f64().unwrap_or_default()),
    )
    .fraction(fraction)
}

pub fn held_by_mac(build: &Stage, next: &str) -> Stage {
    Stage {
        state: StageState::Held,
        value: String::new(),
        unit: String::new(),
        detail: format!("{next}, waits for the Mac"),
        fraction: None,
        stuck: false,
        ..build.clone()
    }
}

pub fn planning(minutes: u64, seconds: u64, expected: f64, ready: &str, on: &str) -> Stage {
    let building = building(minutes, seconds, expected, ready);
    Stage {
        name: StageName::Plan,
        detail: joined(on, &building.detail),
        ..building
    }
}

fn joined(first: &str, then: &str) -> String {
    [first, then]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn planned(
    minutes: f64,
    (from, to): (&str, &str),
    on: &str,
    sid: &str,
    ready: bool,
    agy: bool,
    live: std::path::PathBuf,
) -> Stage {
    let (state, value, unit, detail) = if ready {
        let span = format!("{from} – {to}");
        let value = format!("{minutes}");
        (StageState::Done, value, "min", joined(&span, on))
    } else {
        let why = "no plan came".to_string();
        (StageState::Failed, "✕".to_string(), "", why)
    };
    Stage::new(
        StageName::Plan,
        state,
        value,
        unit,
        detail,
        minutes.max(1.0),
    )
    .ended_session(sid, agy, live)
}

pub fn reused() -> Stage {
    Stage::new(
        StageName::Plan,
        StageState::Done,
        "✓",
        "",
        "reused the plan",
        1.0,
    )
}

pub fn waits_plan(expected: f64) -> Stage {
    Stage::waits(StageName::Build, "after the plan", expected)
}

pub fn plan_stage(plan: Plan, expected: f64, now: &Zoned) -> Stage {
    match plan {
        Plan::Running {
            minutes,
            seconds,
            on,
        } => {
            let usual = Duration::try_from_secs_f64(expected * 60.0).unwrap_or_default();
            let left = usual.saturating_sub(Duration::from_secs(minutes * 60));
            let ready = now.timestamp() + left;
            planning(minutes, seconds, expected, &When::said(ready, now), &on)
        }
        Plan::Ended {
            from,
            to,
            on,
            sid,
            ready,
            agy,
            live,
        } => {
            let minutes = Prices::round(to.duration_since(from).as_secs_f64() / 60.0, 0);
            let (from, to) = (When::said(from, now), When::said(to, now));
            planned(minutes, (&from, &to), &on, &sid, ready, agy, live)
        }
        Plan::Reused => reused(),
    }
}

pub fn to_come(push: f64, release: f64) -> Vec<Stage> {
    vec![
        Stage::waits(StageName::Check, "seconds after the build", 1.0),
        Stage::waits(StageName::Push, "after the check", push),
        Stage::waits(StageName::Release, "after the push", release),
    ]
}

static SUITE_MIN: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"suite \w{7}: ALL CHECKS PASSED.*· (\d+) min$"));
static NOT_PARSED: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"does not parse: ?(.*)"));

fn step_words(step: &str) -> &str {
    match step {
        "scripts" => "scripts being parsed",
        "cargo" => "cargo runs",
        "lock" => "waits for the cargo lock",
        "train" => "queued to ship",
        "linux ci" => "Linux CI runs",
        "tests" => "the changed files' tests run",
        full if full.starts_with("disk full") => full,
        _ => "checking",
    }
}

fn checked_words(line: &str) -> &'static str {
    if line.contains("passes test_docs") {
        "scripts parse, docs pass"
    } else if line.contains("parses") {
        "scripts parse"
    } else {
        "checks passed"
    }
}

pub fn check(s: &Ship, since: &str, at: &str, fixing: bool) -> Result<Stage, Error> {
    let c = StageName::Check;
    match s.check {
        StageState::Running => {
            let secs = s.secs.unwrap_or(0);
            let detail = format!("{} · since {since}", step_words(&s.step));
            Ok(Stage::new(
                c,
                StageState::Running,
                (secs / 60).to_string(),
                "min",
                detail,
                1.0,
            )
            .fraction(0.5)
            .step(&s.step))
        }
        StageState::Done => Ok(match SUITE_MIN.captures(&s.checked) {
            Some(m) => Stage::new(
                c,
                StageState::Done,
                &m[1],
                "min",
                format!("suite passed {at}"),
                m[1].parse().unwrap_or(1.0),
            ),
            None => Stage::new(
                c,
                StageState::Done,
                if at.is_empty() { "✓" } else { at },
                "",
                checked_words(&s.checked),
                1.0,
            ),
        }),
        StageState::Failed => {
            let why = if s.wait.is_empty() {
                match NOT_PARSED.captures(&s.checked) {
                    Some(m) => {
                        let files: Vec<&str> = m[1]
                            .split_whitespace()
                            .map(|f| f.rsplit('/').next().unwrap_or(f))
                            .collect();
                        format!("does not parse: {}", files.join(" "))
                    }
                    None if s.checked.contains("fails test_docs") => "fails test_docs".to_string(),
                    None => "failed".to_string(),
                }
            } else {
                s.wait.clone()
            };
            let fix = if fixing {
                " · a fix session works on it"
            } else {
                ""
            };
            Ok(Stage::new(
                c,
                StageState::Failed,
                "✕",
                "",
                format!("{why}{fix}"),
                1.0,
            ))
        }
        StageState::Waits => Ok(Stage::waits(c, "seconds after the build", 1.0)),
        StageState::Held => Err(no_word(c, StageState::Held)),
    }
}

pub fn push(s: &Ship, at: &str, bugs: Option<BugsHold>, weight: f64) -> Result<Stage, Error> {
    let p = StageName::Push;
    let waits = match bugs {
        Some(BugsHold::Queued(bugs)) => format!("waits for {bugs} bugs"),
        Some(unread @ BugsHold::Unread) => unread.to_string(),
        None => "after the check".to_string(),
    };
    let (value, detail) = match s.push {
        StageState::Waits => ("–", waits.as_str()),
        StageState::Running => ("–", "GitHub not reachable · retrying"),
        StageState::Done => (if at.is_empty() { "–" } else { at }, "to main"),
        StageState::Failed => ("–", "main moved: by hand"),
        StageState::Held => return Err(no_word(p, StageState::Held)),
    };
    Ok(Stage::new(p, s.push, value, "", detail, weight))
}

pub(super) fn released_by(later: bool) -> &'static str {
    if later {
        "with the next release"
    } else {
        "the tests job releases it"
    }
}

pub fn release(s: &Ship, next: Option<&str>, expected: f64) -> Result<Stage, Error> {
    let r = StageName::Release;
    if let (StageState::Running, Some(cut)) = (s.release, &s.cut) {
        let fraction = (cut.seconds.to_f64().unwrap_or_default() / (expected * 60.0)).min(0.95);
        let unit = format!("of ~{expected} min");
        return Ok(Stage::new(
            r,
            StageState::Running,
            cut.minutes.to_string(),
            unit,
            format!("{} · being cut", cut.version),
            expected.max(cut.minutes.to_f64().unwrap_or_default()),
        )
        .fraction(fraction)
        .step(&cut.version));
    }
    let words = match s.release {
        StageState::Waits if s.push == StageState::Done => released_by(false).into(),
        StageState::Waits => next.map_or("after the push".to_string(), |n| format!("next {n}")),
        StageState::Running => "being cut".into(),
        StageState::Done => "released".into(),
        StageState::Failed => "see the release log".into(),
        StageState::Held => return Err(no_word(r, StageState::Held)),
    };
    let nothing = s.nothing.then(|| {
        format!(
            "nothing to release{}",
            s.shipped_in
                .as_ref()
                .map_or(String::new(), |v| format!(" · already shipped in {v}"))
        )
    });
    let detail = nothing.unwrap_or_else(|| {
        if s.later {
            released_by(true).into()
        } else {
            words
        }
    });
    let value = if s.version.is_empty() {
        "–"
    } else {
        &s.version
    };
    Ok(Stage::new(r, s.release, value, "", detail, expected))
}
