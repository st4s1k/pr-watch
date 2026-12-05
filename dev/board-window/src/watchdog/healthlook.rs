use super::clock::Clock;
use super::flowlook::EVERY;
use super::health::Health;
use super::state::WatchState;
use crate::cmds::files::pretty;
use crate::control::health::Problem;
use crate::Error;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const FILE: &str = "healthlook.json";
const CUT: usize = 160;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Found {
    pub key: String,
    pub source: String,
    pub what: String,
    pub since: String,
    #[serde(default)]
    pub clears: bool,
    #[serde(default)]
    pub who: String,
}

pub struct HealthLook {
    pub at: i64,
    pub failed: String,
    pub problems: Vec<Found>,
}

impl HealthLook {
    pub fn problems_of(text: &str) -> Result<Vec<Found>, Error> {
        let got: Value = serde_json::from_str(text)?;
        got["problems"]
            .as_array()
            .ok_or_else(|| Error::Unread(format!("{FILE} has no problems list")))?
            .iter()
            .map(|p| Ok(serde_json::from_value(p.clone())?))
            .collect()
    }

    fn of(text: &str) -> HealthLook {
        let got: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        HealthLook {
            at: got["at"].as_i64().unwrap_or(0),
            failed: got["failed"].as_str().unwrap_or("").to_string(),
            problems: HealthLook::problems_of(text).unwrap_or_default(),
        }
    }

    fn save(&self, state: &dyn WatchState) {
        state.write(
            FILE,
            &format!(
                "{}\n",
                pretty(&json!({"at": self.at, "failed": self.failed, "problems": self.problems}))
            ),
        );
    }

    fn cut(line: &str) -> String {
        line.chars().take(CUT).collect()
    }

    fn stamp(at: Timestamp) -> String {
        at.strftime("%Y-%m-%dT%H:%M:%S.000Z").to_string()
    }

    fn found(key: String, source: &str, what: &str, clears: bool, who: &str) -> Found {
        Found {
            key,
            source: source.to_string(),
            what: HealthLook::cut(what),
            since: String::new(),
            clears,
            who: if clears { String::new() } else { who.into() },
        }
    }

    fn who_of(owner: &str) -> &'static str {
        match owner {
            "maintainer" => "you",
            "dev session" => "the dev chat",
            "tools" => "tools",
            _ => "the watchdog",
        }
    }

    fn dev_lines(problems: &[Problem]) -> Vec<Found> {
        let waits = |p: &&Problem| p.clears || p.owner == "maintainer" || p.owner == "dev session";
        let mut seen = std::collections::HashSet::new();
        problems
            .iter()
            .filter(waits)
            .filter_map(|p| {
                let key = match p.rule.as_str() {
                    "disk" => "dev: disk".to_string(),
                    rule => format!("dev: {rule}: {}", p.what),
                };
                seen.insert(key.clone()).then(|| {
                    let mut f = HealthLook::found(
                        key,
                        "Dev",
                        &p.what,
                        p.clears,
                        HealthLook::who_of(&p.owner),
                    );
                    f.since = p.at.map(HealthLook::stamp).unwrap_or_default();
                    f
                })
            })
            .collect()
    }

    fn app_lines(json: &Value) -> Result<Vec<Found>, Error> {
        let checks = json["checks"]
            .as_array()
            .ok_or_else(|| Error::Unread("prw health gave no checks list".to_string()))?;
        let text = |c: &Value, name: &str| c[name].as_str().unwrap_or("").to_string();
        let open = checks
            .iter()
            .filter(|c| c["level"].as_str() != Some("green"));
        Ok(open
            .map(|c| {
                HealthLook::found(
                    format!("app: {}: {}", text(c, "id"), text(c, "level")),
                    "App",
                    &format!("{}: {}", text(c, "name"), text(c, "text")),
                    c["level"].as_str() != Some("red"),
                    "the dev chat",
                )
            })
            .collect())
    }

    pub fn run(clock: &dyn Clock, state: &dyn WatchState, health: &dyn Health) {
        let saved = HealthLook::of(&state.read(FILE));
        let at = clock.seconds();
        if at - saved.at < EVERY {
            return;
        }
        let stamp = HealthLook::stamp(Timestamp::from_second(at).unwrap_or_default());
        let mut problems = HealthLook::dev_lines(&health.dev_problems());
        let mut failed = String::new();
        match health
            .app_health()
            .and_then(|json| HealthLook::app_lines(&json))
        {
            Ok(lines) => problems.extend(lines),
            Err(why) => {
                failed = why.to_string();
                if failed != saved.failed {
                    state.say(&format!("watchdog: health: {failed}"));
                }
                problems.extend(saved.problems.iter().filter(|p| p.source == "App").cloned());
            }
        }
        for p in &mut problems {
            let kept = saved
                .problems
                .iter()
                .find(|old| old.key == p.key)
                .map(|old| old.since.clone())
                .filter(|s| !s.is_empty());
            p.since = kept
                .or_else(|| Some(p.since.clone()).filter(|s| !s.is_empty()))
                .unwrap_or_else(|| stamp.clone());
        }
        HealthLook {
            at,
            failed,
            problems,
        }
        .save(state);
    }
}
