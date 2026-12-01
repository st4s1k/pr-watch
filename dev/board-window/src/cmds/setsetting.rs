use super::files::{object, pretty, put_beside, say, who, with_lock};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::settings::{
    by_size, by_size_defaults, cell_model, job, lane, model_ok, review_model, BySize, LaneSet,
    RunsWhere, Source, Stage, JOBS, JOB_EFFORTS, LANES, SIZE_EFFORTS,
};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"];
const PARTS: [&str; 8] = [
    "plan.model",
    "plan.effort",
    "build.model",
    "build.effort",
    "workflows",
    "source",
    "runs_on",
    "builders",
];
pub const SOURCES: [&str; 4] = ["subscription", "api", "antigravity", "order"];
const KEEP_DAYS: i64 = 7;
const MAX_DAYS: i64 = 365;
pub const USAGE: &str = "usage: set-setting <runner|bugs|testfix|tools|refactor> \
<plan.model|plan.effort|build.model|build.effort|workflows|source|runs_on> [value] | \
<runner|bugs|testfix|refactor> builders <1 or more> | \
<groom|docsweep|doctor|triage> <model|effort|source> <value> | \
keep-logs-days <7 to 365> | \
by-size <plan|build|review> <S|M|L|XL> <model|effort> <value> | auto-update <on|off>";

pub struct SetSetting;

impl SetSetting {
    fn wrong() -> Error {
        Error::Usage(USAGE.to_string())
    }

    fn known(got: &Result<String, String>, default: &str) -> Value {
        json!(got.as_deref().unwrap_or(default))
    }

    fn source_text(source: &Result<Source, String>) -> Option<&'static str> {
        match source {
            Ok(Source::Subscription) => Some("subscription"),
            Ok(Source::Antigravity) => Some("antigravity"),
            Ok(Source::Api) => Some("api"),
            _ => None,
        }
    }

    fn lane_json(set: &LaneSet, id: &str) -> Value {
        let defaults = lane(&Map::new(), id);
        let stage = |got: &Stage, default: &Stage| {
            json!({
                "model": Self::known(&got.model, default.model.as_deref().unwrap_or_default()),
                "effort": Self::known(&got.effort, default.effort.as_deref().unwrap_or_default()),
            })
        };
        let mut lane = json!({
            "plan": stage(&set.plan, &defaults.plan),
            "build": stage(&set.build, &defaults.build),
            "workflows": set.workflows,
        });
        if let Some(source) = Self::source_text(&set.source) {
            lane["source"] = json!(source);
        }
        if set.runs_on == Ok(RunsWhere::Cloud) {
            lane["runs_on"] = json!("cloud");
        }
        lane
    }

    fn changed(lane: &mut Value, part: &str, value: Option<&str>) {
        match part {
            "workflows" => {
                let now = value.map_or(lane["workflows"] != true, |v| v == "true");
                lane["workflows"] = json!(now);
            }
            "builders" => {
                if let Some(n) = value.and_then(|v| v.parse::<u32>().ok()) {
                    lane["builders"] = json!(n);
                }
            }
            "runs_on" => match value {
                Some("mac") => {
                    lane.as_object_mut().map(|l| l.remove("runs_on"));
                }
                Some("cloud") => lane["runs_on"] = json!("cloud"),
                _ => {}
            },
            "source" => match value {
                Some("order") => {
                    lane.as_object_mut().map(|l| l.remove("source"));
                }
                Some(v) if SOURCES.contains(&v) => lane["source"] = json!(v),
                _ => {}
            },
            _ => {
                let (stage, key) = part.split_once('.').unwrap_or((part, ""));
                if let Some(v) = value.filter(|v| !v.is_empty()) {
                    lane[stage][key] = json!(v);
                }
            }
        }
    }

    fn shown(lane: &Value, part: &str) -> String {
        let at = part.split('.').try_fold(lane, |o, k| o.get(k));
        match at {
            Some(Value::Bool(b)) => (if *b { "on" } else { "off" }).into(),
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None if part == "builders" => "1".into(),
            None if part == "source" => "order".into(),
            None if part == "runs_on" => "mac".into(),
            None => "undefined".into(),
        }
    }

    fn edit(
        tools: &Path,
        change: impl FnOnce(&mut Map<String, Value>) -> Option<(String, String, String)>,
    ) -> Result<Option<(String, String, String)>, Error> {
        let file = DevHome::of(tools).join("state/sessions.json");
        let lock = DevHome::of(tools).join("state/sessions.json.lock");
        with_lock(&lock, || {
            let mut all = object(&file);
            let said = change(&mut all);
            put_beside(&file, &(pretty(&Value::Object(all)) + "\n")).map(|_| said)
        })?
    }

    fn tell(tools: &Path, board: bool, said: Option<(String, String, String)>) {
        let Some((name, was, now)) = said.filter(|(_, was, now)| was != now) else {
            return;
        };
        say(
            tools,
            &format!("setting: {name}: {was} → {now}, {}", who(board)),
        );
    }

    fn auto_update(tools: &Path, value: &str) -> Result<Option<(String, String, String)>, Error> {
        let on = match value {
            "on" => true,
            "off" => false,
            _ => return Err(Self::wrong()),
        };
        Self::edit(tools, |all| {
            let was = all
                .get("autoUpdate")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            all.insert("autoUpdate".into(), json!(on));
            let word = |b: bool| (if b { "on" } else { "off" }).to_string();
            Some(("auto-update".into(), word(was), word(on)))
        })
    }

    fn keep_days(tools: &Path, text: &str) -> Result<Option<(String, String, String)>, Error> {
        let days = text
            .parse::<i64>()
            .ok()
            .filter(|d| (KEEP_DAYS..=MAX_DAYS).contains(d))
            .ok_or_else(Self::wrong)?;
        Self::edit(tools, |all| {
            let was = all.get("keepLogsDays").map_or(KEEP_DAYS.to_string(), |v| {
                v.as_i64().map_or(v.to_string(), |n| n.to_string())
            });
            all.insert("keepLogsDays".into(), json!(days));
            Some(("days the logs are kept".into(), was, days.to_string()))
        })
    }

    fn by_size_json(rows: &BySize) -> Value {
        let row = |stage: &str| -> Map<String, Value> {
            by_size_defaults(stage)
                .iter()
                .map(|(size, ..)| {
                    let (model, effort) = rows.cell(stage, size);
                    (
                        (*size).to_string(),
                        json!({"model": model, "effort": effort}),
                    )
                })
                .collect()
        };
        json!({"plan": row("plan"), "build": row("build"), "review": row("review")})
    }

    fn by_size_part(
        tools: &Path,
        stage: &str,
        size: &str,
        part: &str,
        value: &str,
    ) -> Result<Option<(String, String, String)>, Error> {
        if !["plan", "build", "review"].contains(&stage)
            || !by_size_defaults(stage).iter().any(|(s, ..)| *s == size)
            || !["model", "effort"].contains(&part)
        {
            return Err(Self::wrong());
        }
        if stage == "review" && part == "model" && !review_model(value) {
            return Err(Error::Refused(format!(
                "by size review {size} model \"{value}\": a review never runs on Sonnet or Haiku"
            )));
        }
        if (part == "model" && !cell_model(stage, value))
            || (part == "effort" && !SIZE_EFFORTS.contains(&value))
        {
            return Err(Self::wrong());
        }
        Self::edit(tools, |all| {
            let mut now = Self::by_size_json(&by_size(all));
            let was = now[stage][size][part]
                .as_str()
                .unwrap_or_default()
                .to_string();
            now[stage][size][part] = json!(value);
            all.insert("bySize".into(), now);
            Some((format!("by size {stage} {size} {part}"), was, value.into()))
        })
    }

    fn lane_part(
        tools: &Path,
        runner: &str,
        part: &str,
        value: Option<&str>,
    ) -> Result<Option<(String, String, String)>, Error> {
        let at = RUNNERS.iter().position(|r| *r == runner);
        if at.is_none()
            || !PARTS.contains(&part)
            || (part != "workflows" && value.is_none_or(str::is_empty))
            || (part == "runs_on" && !matches!(value, Some("mac" | "cloud")))
        {
            return Err(Self::wrong());
        }
        let (key, id) = LANES[at.unwrap_or_default()];
        if part == "builders" {
            if runner == "tools" {
                return Err(Error::Refused(
                    "tools builders: the tools runner has one builder".into(),
                ));
            }
            value
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n >= 1)
                .ok_or_else(Self::wrong)?;
        }
        Self::edit(tools, |all| {
            let got = all
                .get(id)
                .or_else(|| all.get(key))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut now = Value::Object(got.clone());
            let checked = Self::lane_json(&lane(&got, id), id);
            for (part, value) in checked.as_object().into_iter().flatten() {
                now[part] = value.clone();
            }
            if checked.get("source").is_none() {
                now.as_object_mut().map(|l| l.remove("source"));
            }
            if checked.get("runs_on").is_none() {
                now.as_object_mut().map(|l| l.remove("runs_on"));
            }
            let was = Self::shown(&now, part);
            Self::changed(&mut now, part, value);
            let after = Self::shown(&now, part);
            if !key.is_empty() && key != id {
                all.remove(key);
            }
            all.insert(id.into(), now);
            Some((format!("{runner} {part}"), was, after))
        })
    }

    fn job_part(
        tools: &Path,
        key: &str,
        part: &str,
        value: &str,
    ) -> Result<Option<(String, String, String)>, Error> {
        if !JOBS.iter().any(|(k, ..)| *k == key) {
            return Err(Self::wrong());
        }
        let ok = match part {
            "model" => model_ok(value),
            "effort" => JOB_EFFORTS.contains(&value),
            "source" => SOURCES.contains(&value),
            _ => false,
        };
        if !ok {
            return Err(Self::wrong());
        }
        if (part, value) == ("source", "antigravity") {
            crate::reader::agy::mark_stale(&DevHome::of(tools).join("state"));
        }
        Self::edit(tools, |all| {
            let mut without = all.clone();
            without.remove(key);
            let fallback = job(&without, key);
            let current = job(all, key);
            let mut now = all
                .get(key)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            now.extend(json!({
                "model": current.model.as_deref().or(fallback.model.as_deref()).unwrap_or("opus"),
                "effort": current.effort.as_deref().or(fallback.effort.as_deref()).unwrap_or("high"),
            }).as_object().cloned().unwrap_or_default());
            match Self::source_text(&current.source) {
                Some(source) => now.insert("source".into(), json!(source)),
                None => now.remove("source"),
            };
            let was = Self::shown(&Value::Object(now.clone()), part);
            if (part, value) == ("source", "order") {
                now.remove("source");
            } else {
                now.insert(part.into(), json!(value));
            }
            all.insert(key.into(), Value::Object(now));
            Some((format!("{key} {part}"), was, value.into()))
        })
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let at = |i: usize| args.get(i).map(String::as_str);
        let said = match at(0).unwrap_or("") {
            "keep-logs-days" => Self::keep_days(tools, at(1).unwrap_or(""))?,
            "auto-update" => Self::auto_update(tools, at(1).unwrap_or(""))?,
            "by-size" => Self::by_size_part(
                tools,
                at(1).unwrap_or(""),
                at(2).unwrap_or(""),
                at(3).unwrap_or(""),
                at(4).unwrap_or(""),
            )?,
            job if JOBS.iter().any(|(k, ..)| *k == job) => {
                Self::job_part(tools, job, at(1).unwrap_or(""), at(2).unwrap_or(""))?
            }
            runner => Self::lane_part(tools, runner, at(1).unwrap_or(""), at(2))?,
        };
        Self::tell(tools, board, said);
        Ok(String::new())
    }
}
