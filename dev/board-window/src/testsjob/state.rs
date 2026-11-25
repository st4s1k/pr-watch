// The tests job's state file, state/tests-job.json, as the job moves on: what the devboard's Tests job card shows
// (src/reader/testsjob.rs reads it). It was runner/ts/testsjob.ts and `testsJobFile` in devboard/hooks/statefiles.ts.
use crate::cmds::files::{pretty, put_beside};
use crate::reader::holds::iso;
use jiff::Zoned;
use serde_json::{json, Map, Value};
use std::path::Path;

/// What the file is told: a state, Queued (a failed test queued as a bug item: the state stays failed), or Pages (a failed page
/// test, when only page tests failed: the state stays failed and the file says they are page tests)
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

/// The tests job's state file as a folder's path: its reads and writes, and the step it moves on by
pub struct JobFile<'a> {
    pub path: &'a Path,
}

impl JobFile<'_> {
    /// The file as read: a field of another type reads as less, and one the job does not write goes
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

    /// The file after `step` at `now`. `tag`: the release it runs, or `main <sha7>` for a release cut's suite ("": the one before).
    /// `detail`: with running, the kind of run (nightly); with failed, a test that failed; with queued, one queued as a bug item; else a note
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
            file.insert("tag".to_string(), json!(last)); // idle shows the last suite that ended, not one cut off mid-run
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
                    file.insert("pages".to_string(), json!(true)); // only page tests failed: parked, the release goes
                }
            } else {
                file.insert("note".to_string(), json!(detail));
            }
        }
        let since = old.get("since").and_then(Value::as_str).and_then(iso);
        if let (Step::Passed | Step::Failed, Some(since)) = (step, since) {
            // a suite ended: its minutes, and it is the last one done
            let minutes =
                (now.timestamp().as_millisecond() - since.as_millisecond()) as f64 / 60000.0;
            file.insert(
                "minutes".to_string(),
                json!(minutes.round_ties_even() as i64),
            );
            let mut done = json!({ "tag": file.get("tag"), "state": step.as_str(), "at": at });
            if let Some(kind) = file.get("kind") {
                done["kind"] = kind.clone();
            }
            file.insert("lastDone".to_string(), done);
        }
        Value::Object(file)
    }

    fn read(&self) -> Value {
        std::fs::read_to_string(self.path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null)
    }

    /// Never half a file: the devboard may read it any moment
    fn write(&self, value: &Value) {
        let _ = self.path.parent().map(std::fs::create_dir_all);
        let _ = put_beside(self.path, &pretty(value));
    }

    /// tests-job.json after `step` of the tests job
    pub fn write_step(&self, step: Step, tag: &str, detail: &str, now: &Zoned) {
        self.write(&Self::next(&self.read(), step, tag, detail, now));
    }

    /// tests-job.json with the SonarQube line set; the rest as it is
    pub fn sonar_line(&self, text: &str) {
        let mut kept = Self::kept(&self.read());
        kept.insert("sonar".to_string(), json!(text));
        self.write(&Value::Object(kept));
    }
}
