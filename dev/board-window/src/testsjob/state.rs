use crate::cmds::files::{pretty, put_unique};
use crate::reader::holds::iso;
use crate::whole::Whole;
use jiff::{SignedDuration, Zoned};
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};
use std::path::Path;

const LONGEST_SUITE: SignedDuration = SignedDuration::from_hours(3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Running,
    Idle,
    Passed,
    Failed,
    Paused,
    Off,
    Queued,
    Pages,
}

impl Step {
    pub fn as_str(self) -> &'static str {
        match self {
            Step::Running => "running",
            Step::Idle => "idle",
            Step::Passed => "passed",
            Step::Failed => "failed",
            Step::Paused => "paused",
            Step::Off => "off",
            Step::Queued => "queued",
            Step::Pages => "pages",
        }
    }
}

pub struct JobFile<'a> {
    pub path: &'a Path,
}

impl JobFile<'_> {
    fn kept(raw: &Value) -> Map<String, Value> {
        let mut out = Map::new();
        for key in ["state", "at", "tag", "since", "note", "kind", "sonar"] {
            if let Some(text) = raw[key].as_str() {
                out.insert(key.to_string(), json!(text));
            }
        }
        for key in ["failed", "queued"] {
            if let Some(list) = raw[key].as_array() {
                out.insert(
                    key.to_string(),
                    list.iter().filter(|v| v.is_string()).cloned().collect(),
                );
            }
        }
        if raw["pages"].as_bool() == Some(true) {
            out.insert("pages".to_string(), json!(true));
        }
        if raw["minutes"].is_number() {
            out.insert("minutes".to_string(), raw["minutes"].clone());
        }
        let last = &raw["lastDone"];
        if let Some(state) = last["state"].as_str() {
            let mut done = json!({ "tag": last["tag"].as_str(), "state": state, "at": last["at"].as_str().unwrap_or("") });
            if let Some(kind) = last["kind"].as_str() {
                done["kind"] = json!(kind);
            }
            out.insert("lastDone".to_string(), done);
        }
        out
    }

    pub fn next(old: &Value, step: Step, tag: &str, detail: &str, now: &Zoned) -> Value {
        let old = Self::kept(old);
        let at = now.strftime("%Y-%m-%dT%H:%M:%S").to_string();
        let mut file = old.clone();
        file.insert(
            "state".to_string(),
            json!(if matches!(step, Step::Queued | Step::Pages) {
                "failed"
            } else {
                step.as_str()
            }),
        );
        file.insert("at".to_string(), json!(at));
        if !tag.is_empty() {
            file.insert("tag".to_string(), json!(tag));
        }
        let last_tag = old
            .get("lastDone")
            .and_then(|done| done["tag"].as_str())
            .filter(|tag| !tag.is_empty());
        if let (Step::Idle, Some(last)) = (step, last_tag) {
            file.insert("tag".to_string(), json!(last));
        }
        if step == Step::Running {
            file.insert("since".to_string(), json!(at));
            file.insert("failed".to_string(), json!([]));
            file.insert("queued".to_string(), json!([]));
            file.remove("pages");
            file.remove("kind");
            if !detail.is_empty() {
                file.insert("kind".to_string(), json!(detail));
            }
        } else if !detail.is_empty() {
            if matches!(step, Step::Failed | Step::Queued | Step::Pages) {
                let key = if step == Step::Queued {
                    "queued"
                } else {
                    "failed"
                };
                let mut list = old
                    .get(key)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                list.push(json!(detail));
                file.insert(key.to_string(), Value::Array(list));
                if step == Step::Pages {
                    file.insert("pages".to_string(), json!(true));
                }
            } else {
                file.insert("note".to_string(), json!(detail));
            }
        }
        let since = old.get("since").and_then(Value::as_str).and_then(iso);
        if let (Step::Passed | Step::Failed, Some(since)) = (step, since) {
            let minutes = (now.timestamp().as_millisecond() - since.as_millisecond())
                .to_f64()
                .unwrap_or_default()
                / 60000.0;
            file.insert(
                "minutes".to_string(),
                json!(Whole::of(minutes.round_ties_even())),
            );
            let mut done = json!({ "tag": file.get("tag"), "state": step.as_str(), "at": at });
            if let Some(kind) = file.get("kind") {
                done["kind"] = kind.clone();
            }
            file.insert("lastDone".to_string(), done);
        }
        Value::Object(file)
    }

    pub fn suite_runs(raw: &Value, now: &Zoned) -> bool {
        let since = raw["since"].as_str().and_then(iso);
        raw["state"].as_str() == Some(Step::Running.as_str())
            && since.is_some_and(|since| now.timestamp().duration_since(since) < LONGEST_SUITE)
    }

    pub fn running(&self, now: &Zoned) -> bool {
        Self::suite_runs(&self.read(), now)
    }

    fn read(&self) -> Value {
        std::fs::read_to_string(self.path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null)
    }

    fn write(&self, value: &Value) {
        let _ = self.path.parent().map(std::fs::create_dir_all);
        let _ = put_unique(self.path, &pretty(value));
    }

    pub fn write_step(&self, step: Step, tag: &str, detail: &str, now: &Zoned) {
        self.write(&Self::next(&self.read(), step, tag, detail, now));
    }

    pub fn sonar_line(&self, text: &str) {
        let mut kept = Self::kept(&self.read());
        kept.insert("sonar".to_string(), json!(text));
        self.write(&Value::Object(kept));
    }
}
