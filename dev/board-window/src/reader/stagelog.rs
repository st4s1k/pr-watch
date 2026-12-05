use super::flight::Flight;
use super::shipping::{Ship, StageState};
use super::stages::StageName;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub const QUEUE: &str = "state/queue.log";

static SUITE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"  release suite (?:again )?on (\w{7})").expect("a fixed pattern")
});

const RELEASE_WORDS: [&str; 9] = [
    "release suite",
    "release goes",
    "suite passed on",
    "release waits",
    "waits for the runner's push",
    "waits for the runner's release suite",
    "waits for the tests runner's",
    "released v",
    "nothing to release",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Keep {
    pub words: Vec<String>,
    pub since: String,
}

impl Keep {
    pub fn lines<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let stamp = |l: &str| l.get(..16).map(str::to_string).unwrap_or_default();
        text.lines()
            .filter(|l| stamp(l) >= self.since && self.words.iter().any(|w| l.contains(w.as_str())))
            .collect()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Opens {
    pub logs: Vec<(String, String)>,
    pub keep: Keep,
}

impl Opens {
    pub fn files(logs: &[(String, String)]) -> Opens {
        Opens {
            logs: logs.to_vec(),
            keep: Keep::default(),
        }
    }

    pub fn push(ship: &Ship) -> Opens {
        let mut words = vec![
            format!("{} replayed over main", ship.commit),
            format!("push of {}", ship.commit),
            "push failed (GitHub".to_string(),
            "main moved under".to_string(),
        ];
        words.extend(ship.pushed.iter().map(|p| format!("pushed {p} to main")));
        Opens {
            logs: vec![("push".into(), QUEUE.into())],
            keep: Keep {
                words,
                since: Self::since(ship),
            },
        }
    }

    pub fn release(ship: &Ship, queue: &[String]) -> Opens {
        let mut words: Vec<String> = RELEASE_WORDS
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        words.extend(Some(ship.version.clone()).filter(|v| !v.is_empty()));
        let mut logs = vec![("queue".to_string(), QUEUE.to_string())];
        if let Some(sha) = queue.iter().rev().find_map(|l| SUITE.captures(l)) {
            logs.push((
                "release suite".into(),
                format!("sessions/suite-{}.log", &sha[1]),
            ));
        }
        if !ship.version.is_empty() {
            logs.push((
                "release cut".into(),
                format!("sessions/release-{}.log", ship.version),
            ));
        }
        Opens {
            logs,
            keep: Keep {
                words,
                since: Self::since(ship),
            },
        }
    }

    fn since(ship: &Ship) -> String {
        ship.checked.get(..16).unwrap_or("").to_string()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub stage: StageName,
    pub commit: String,
    pub opens: Opens,
    pub live: bool,
}

impl Want {
    pub fn of(f: &Flight, name: StageName) -> Option<Want> {
        let stage = f.stages.iter().find(|s| s.name == name)?;
        let opens = match name {
            StageName::Check if stage.state != StageState::Waits => Opens::files(&f.check_logs),
            StageName::Push | StageName::Release => stage.opens.clone(),
            _ => return None,
        };
        (!opens.logs.is_empty()).then(|| Want {
            stage: name,
            commit: f.commit.clone(),
            opens,
            live: stage.state == StageState::Running,
        })
    }
}
