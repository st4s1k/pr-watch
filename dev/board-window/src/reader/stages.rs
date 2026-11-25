// The stages an item goes through and the words each says (the read in Rust, parts 7 and 8): one type for every lane's In flight,
// its state one of waits, running, done, failed or held. The runners' lanes have Build, Check, Push and Release; the Tools lane
// Build, Check, Merge and Live. A state the window has no word for is an error, shown red: never a guess. It was the stage
// words in devboard/hooks/reader/flight.ts and stages.ts.
use super::hang::{hours_minutes, usually};
use super::shipping::{Ship, StageState};
use super::stagelog::Opens;
use crate::Error;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum StageName {
    Build,
    Check,
    Push,
    Release,
    Merge,
    Live,
}

impl StageName {
    /// As the card says it
    pub fn word(self) -> &'static str {
        match self {
            StageName::Build => "Build",
            StageName::Check => "Check",
            StageName::Push => "Push",
            StageName::Release => "Release",
            StageName::Merge => "Merge",
            StageName::Live => "Live",
        }
    }
}

/// One stage: its number and unit ("12", "of ~30 min"), its words, its share of the journey bar and how far it is
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stage {
    pub name: StageName,
    pub state: StageState,
    pub value: String,
    pub unit: String,
    pub detail: String,
    pub weight: f64,
    /// How far a running stage is, up to 0.95; none: the bar takes half
    #[serde(default)]
    pub fraction: Option<f64>,
    /// The step a running stage is on (the Check's cargo, the Release's version)
    #[serde(default)]
    pub step: String,
    /// Past three times its usual time with no sign of life: the watchdog is on it
    #[serde(default)]
    pub stuck: bool,
    /// A finished Build's session id: the Build stage opens its steps when no session runs
    #[serde(default)]
    pub session: String,
    #[serde(default)]
    pub opens: Opens,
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
        }
    }

    pub fn opens(self, opens: Opens) -> Stage {
        Stage { opens, ..self }
    }

    /// A finished Build whose session `sid` left steps to read
    pub fn session(self, sid: &str) -> Stage {
        Stage {
            session: sid.into(),
            ..self
        }
    }

    /// A stage before its turn: a dim mark, no number, what it waits for
    pub fn waits(name: StageName, detail: &str, weight: f64) -> Stage {
        Stage::new(name, StageState::Waits, "–", "", detail, weight)
    }

    pub fn fraction(self, fraction: f64) -> Stage {
        Stage {
            fraction: Some(fraction),
            ..self
        }
    }

    pub fn step(self, step: &str) -> Stage {
        Stage {
            step: step.into(),
            ..self
        }
    }

    /// Stuck: amber, how long it ran awake, its usual time and what the watchdog does about it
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

/// The error for a state a stage has no word for
fn no_word(name: StageName, state: StageState) -> Error {
    Error::Unread(format!(
        "{}: no word for {}",
        name.word(),
        format!("{state:?}").to_lowercase()
    ))
}

/// The Build of an item in the middle of shipping: done, with its minutes and times when its build is found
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

/// The Build of an item being built: running, its minutes against its expected, when it is ready
pub fn building(minutes: u64, seconds: u64, expected: f64, ready: &str) -> Stage {
    let fraction = (seconds as f64 / (expected * 60.0)).min(0.95);
    Stage::new(
        StageName::Build,
        StageState::Running,
        minutes.to_string(),
        format!("of ~{expected} min"),
        format!("ready ~{ready}"),
        expected.max(minutes as f64),
    )
    .fraction(fraction)
}

/// The Build of an item whose plan session runs: no expected time, a plan's length is not a build's
pub fn planning(minutes: u64, since: &str) -> Stage {
    Stage::new(
        StageName::Build,
        StageState::Running,
        minutes.to_string(),
        "min",
        format!("planning · since {since}"),
        30.0,
    )
    .fraction(0.5)
}

/// The three stages after a Build that has not finished
pub fn to_come(push: f64, release: f64) -> Vec<Stage> {
    vec![
        Stage::waits(StageName::Check, "seconds after the build", 1.0),
        Stage::waits(StageName::Push, "after the check", push),
        Stage::waits(StageName::Release, "after the push", release),
    ]
}

static SUITE_MIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"suite \w{7}: ALL CHECKS PASSED.*· (\d+) min$").expect("a fixed pattern")
});
static NOT_PARSED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"does not parse: ?(.*)").expect("a fixed pattern"));

/// What a running Check says of its step
fn step_words(step: &str) -> &'static str {
    match step {
        "scripts" => "scripts being parsed",
        "cargo" => "cargo runs",
        "lock" => "waits for the cargo lock",
        "tests" => "the changed files' tests run",
        _ => "checking",
    }
}

/// A Check that passed, in words, by its last line: the scripts parse, and test_docs passed when the docs changed
fn checked_words(line: &str) -> &'static str {
    if line.contains("passes test_docs") {
        "scripts parse, docs pass"
    } else if line.contains("parses") {
        "scripts parse"
    } else {
        "checks passed"
    }
}

/// The Check of an item handed to its check: running (since when, on which step), done (when, and in words), or failed (with
/// why, and that a fix session works on it); `since`: "HH:MM" its ship began
pub fn check(s: &Ship, since: &str, fixing: bool) -> Result<Stage, Error> {
    let c = StageName::Check;
    let at = s.checked.get(11..16).unwrap_or("");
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
            let why = match NOT_PARSED.captures(&s.checked) {
                Some(m) => {
                    let files: Vec<&str> = m[1]
                        .split_whitespace()
                        .map(|f| f.rsplit('/').next().unwrap_or(f))
                        .collect();
                    format!("does not parse: {}", files.join(" "))
                }
                None if s.checked.contains("fails test_docs") => "fails test_docs".to_string(),
                None => "failed".to_string(),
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

/// The Push of an item handed to its check; `at`: when its push line was written ("HH:MM")
pub fn push(s: &Ship, at: &str, weight: f64) -> Result<Stage, Error> {
    let p = StageName::Push;
    let (value, detail) = match s.push {
        StageState::Waits => ("–", "after the check"),
        StageState::Running => ("–", "GitHub not reachable · retrying"),
        StageState::Done => (if at.is_empty() { "–" } else { at }, "to main"),
        StageState::Failed => ("–", "main moved: by hand"),
        StageState::Held => return Err(no_word(p, StageState::Held)),
    };
    Ok(Stage::new(p, s.push, value, "", detail, weight))
}

/// The Release of an item handed to its check: being cut, waiting for the next version, done, failed, nothing to release, or
/// with the next release; `next`: "patch, v1.2.4"; `expected`: minutes a release usually takes
pub fn release(s: &Ship, next: Option<&str>, expected: f64) -> Result<Stage, Error> {
    let r = StageName::Release;
    if let (StageState::Running, Some(cut)) = (s.release, &s.cut) {
        let fraction = (cut.seconds as f64 / (expected * 60.0)).min(0.95);
        let unit = format!("of ~{expected} min");
        return Ok(Stage::new(
            r,
            StageState::Running,
            cut.minutes.to_string(),
            unit,
            format!("{} · being cut", cut.version),
            expected.max(cut.minutes as f64),
        )
        .fraction(fraction)
        .step(&cut.version));
    }
    let words = match s.release {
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
            "with the next release".into()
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
