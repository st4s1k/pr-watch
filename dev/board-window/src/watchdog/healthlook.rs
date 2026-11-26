use super::flowlook::EVERY;
use super::WatchWorld;
use crate::cmds::files::pretty;
use crate::control::health::Problem;
use crate::devchat::NAME as DEV;
use crate::Error;
use serde_json::{json, Value};

pub const FILE: &str = "healthlook.json";
const CUT: usize = 160;

pub struct HealthLook {
    pub at: i64,
    pub failed: String,
    pub told: Vec<String>,
}

impl HealthLook {
    fn of(text: &str) -> HealthLook {
        let got: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let told = got["told"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str().map(String::from))
            .collect();
        HealthLook {
            at: got["at"].as_i64().unwrap_or(0),
            failed: got["failed"].as_str().unwrap_or("").to_string(),
            told,
        }
    }

    fn save(&self, w: &mut dyn WatchWorld) {
        w.write(
            FILE,
            &format!(
                "{}\n",
                pretty(&json!({"at": self.at, "failed": self.failed, "told": self.told}))
            ),
        );
    }

    fn cut(line: String) -> String {
        line.chars().take(CUT).collect()
    }

    fn dev_lines(problems: &[Problem]) -> Vec<(String, String)> {
        let waits = |p: &&Problem| p.owner == "maintainer" || p.owner == "dev session";
        problems
            .iter()
            .filter(waits)
            .map(|p| {
                (
                    match p.rule.as_str() {
                        "disk" => "dev: disk".to_string(),
                        rule => format!("dev: {rule}: {}", p.what),
                    },
                    HealthLook::cut(format!("Health: {}", p.line)),
                )
            })
            .collect()
    }

    fn app_lines(json: &Value) -> Result<Vec<(String, String)>, Error> {
        let checks = json["checks"]
            .as_array()
            .ok_or_else(|| Error::Unread("prw health gave no checks list".to_string()))?;
        let text = |c: &Value, name: &str| c[name].as_str().unwrap_or("").to_string();
        let open = checks
            .iter()
            .filter(|c| c["level"].as_str() != Some("green"));
        Ok(open
            .map(|c| {
                (
                    format!("app: {}: {}", text(c, "id"), text(c, "level")),
                    HealthLook::cut(format!(
                        "Health: app: {}: {}",
                        text(c, "name"),
                        text(c, "text")
                    )),
                )
            })
            .collect())
    }

    pub fn run(w: &mut dyn WatchWorld) {
        let saved = HealthLook::of(&w.read(FILE));
        let at = w.seconds();
        if at - saved.at < EVERY {
            return;
        }
        let mut now = HealthLook::dev_lines(&w.dev_problems());
        let mut failed = String::new();
        match w.app_health().and_then(|json| HealthLook::app_lines(&json)) {
            Ok(lines) => now.extend(lines),
            Err(why) => {
                failed = why.to_string();
                if failed != saved.failed {
                    w.say(&format!("watchdog: health: {failed}"));
                }
                now.extend(
                    saved
                        .told
                        .iter()
                        .filter(|k| k.starts_with("app: "))
                        .map(|k| (k.clone(), String::new())),
                );
            }
        }
        let unsaid: Vec<&str> = now
            .iter()
            .filter(|(key, line)| !line.is_empty() && !saved.told.contains(key))
            .map(|(_, line)| line.as_str())
            .collect();
        let mut told: Vec<String> = now
            .iter()
            .map(|(key, _)| key.clone())
            .filter(|key| saved.told.contains(key))
            .collect();
        if !unsaid.is_empty() {
            match w.tell(&unsaid.join("\n")) {
                None => told = now.iter().map(|(key, _)| key.clone()).collect(),
                Some(why) => w.say(&format!("watchdog: health: {DEV} not reached ({why})")),
            }
        }
        HealthLook { at, failed, told }.save(w);
    }
}
