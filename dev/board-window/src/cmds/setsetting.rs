use super::files::{object, pretty, put_unique, say, strict_object, who, with_lock};
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::agy;
use crate::reader::settings::{
    by_size, by_size_defaults, cell_model, job, lane, model_ok, review_model, sizes_json, LaneSet,
    RunsWhere, Source, Stage, JOB_EFFORTS, JOB_SETTINGS, LANES, SIZE_EFFORTS,
};
use crate::reader::sources::Step;
use crate::session::agy::Agy;
use crate::session::chain::Chain;
use serde_json::{json, Map, Value};
use std::path::Path;

pub const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"];
const PARTS: [&str; 9] = [
    "plan.model",
    "plan.effort",
    "build.model",
    "build.effort",
    "workflows",
    "source",
    "runs_on",
    "cache-ttl",
    "workers",
];
pub const SOURCES: [&str; 4] = ["subscription", "api", "antigravity", "order"];
const KEEP_DAYS: i64 = 7;
const MAX_DAYS: i64 = 365;
pub const USAGE: &str = "usage: set-setting <runner|bugs|testfix|tools|refactor> \
<plan.model|plan.effort|build.model|build.effort|workflows|source|runs_on|cache-ttl> [value] | \
<runner|bugs|testfix|tools|refactor> workers <1 or more> | \
<groom|dig|docsweep|docsfull|doctor|triage|finder|optimizer|retry|queue-add> <model|effort|source> <value> | \
<groom|dig|docsweep|docsfull|doctor|triage|finder|optimizer|retry|queue-add> <source word> <model|effort> <value> | \
keep-logs-days <7 to 365> | \
by-size <api|antigravity-claude-subscription|antigravity-gemini-subscription|subscription|antigravity-claude-api|antigravity-gemini-api> \
<plan|build|review> <S|M|L|XL> <model|effort> <value> | auto-update <on|off> | autoScaleWorkers <true|false>";

pub struct SetSetting;

fn agy_effort_allowed(cat: &agy::AgyCatalog, model: &str, effort: &str) -> bool {
    match cat.efforts_of(model) {
        Some(list) => list.iter().any(|e| e == effort),
        None => ["low", "medium", "high", "xhigh"].contains(&effort),
    }
}

struct LaneEdit {
    said: Option<(String, String, String)>,
    flipped_auto_scale: bool,
}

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
            "workers" => {
                if let Some(n) = value.and_then(|v| v.parse::<u32>().ok()) {
                    lane["workers"] = json!(n);
                }
            }
            "runs_on" => match value {
                Some("mac") => {
                    lane.as_object_mut().map(|l| l.remove("runs_on"));
                }
                Some("cloud") => lane["runs_on"] = json!("cloud"),
                _ => {}
            },
            "cache-ttl" => match value {
                Some("default") => {
                    lane.as_object_mut().map(|l| l.remove("cache-ttl"));
                }
                Some(v) => lane["cache-ttl"] = json!(v),
                None => {}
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
            None if part == "workers" => "1".into(),
            None if part == "source" => "order".into(),
            None if part == "runs_on" => "mac".into(),
            None if part == "cache-ttl" => "default".into(),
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
            let mut all = strict_object(&file, "state/sessions.json")?;
            let said = change(&mut all);
            put_unique(&file, &(pretty(&Value::Object(all)) + "\n")).map(|()| said)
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

    fn auto_scale_workers(
        tools: &Path,
        value: &str,
    ) -> Result<Option<(String, String, String)>, Error> {
        let on = match value {
            "true" => true,
            "false" => false,
            _ => return Err(Self::wrong()),
        };
        Self::edit(tools, |all| {
            let was = all
                .get("autoScaleWorkers")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            all.insert("autoScaleWorkers".into(), json!(on));
            let word = |b: bool| (if b { "on" } else { "off" }).to_string();
            Some(("auto-scale workers".into(), word(was), word(on)))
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

    fn by_size_part(
        tools: &Path,
        word: &str,
        stage: &str,
        size: &str,
        part: &str,
        value: &str,
    ) -> Result<Option<(String, String, String)>, Error> {
        let Some(step) = Step::ALL.into_iter().find(|step| step.word() == word) else {
            return Err(Self::wrong());
        };
        if !["plan", "build", "review"].contains(&stage)
            || !by_size_defaults(stage).iter().any(|row| row.size == size)
            || !["model", "effort"].contains(&part)
        {
            return Err(Self::wrong());
        }
        if stage == "review" && part == "model" && !review_model(value) {
            return Err(Error::Refused(format!(
                "by size {word} review {size} model \"{value}\": a review never runs on Sonnet or Haiku"
            )));
        }
        if (part == "model" && !cell_model(stage, value))
            || (part == "effort" && !SIZE_EFFORTS.contains(&value))
        {
            return Err(Self::wrong());
        }
        if matches!(step, Step::Agy(..)) {
            let state = DevHome::of(tools).join("state");
            let cat = agy::cached(
                std::fs::read_to_string(state.join(agy::FILE))
                    .ok()
                    .as_deref(),
            );
            if part == "model" && !Chain::offers(&step, value, &cat) {
                return Err(Error::Refused(format!(
                    "by size {word} {stage} {size} model \"{value}\": {} does not list this model",
                    step.label()
                )));
            }
            if part == "effort" {
                let all = object(&state.join("sessions.json"));
                let model = by_size(&all).cell(word, stage, size).0;
                if !agy_effort_allowed(&cat, &model, value) {
                    return Err(Error::Refused(format!(
                        "by size {word} {stage} {size} effort \"{value}\": {model} does not take this effort"
                    )));
                }
            }
        }
        Self::edit(tools, |all| {
            let mut now = sizes_json(&by_size(all));
            let was = now[word][stage][size][part]
                .as_str()
                .unwrap_or_default()
                .to_string();
            now[word][stage][size][part] = json!(value);
            all.insert("bySize".into(), now);
            Some((
                format!("by size {word} {stage} {size} {part}"),
                was,
                value.into(),
            ))
        })
    }

    fn lane_part(
        tools: &Path,
        runner: &str,
        part: &str,
        value: Option<&str>,
        disable_auto_scale: bool,
    ) -> Result<LaneEdit, Error> {
        let at = RUNNERS.iter().position(|r| *r == runner);
        if at.is_none()
            || !PARTS.contains(&part)
            || (part != "workflows" && value.is_none_or(str::is_empty))
            || (part == "runs_on" && !matches!(value, Some("mac" | "cloud")))
        {
            return Err(Self::wrong());
        }
        let (key, id) = LANES[at.unwrap_or_default()];
        if part == "cache-ttl" && !matches!(value, Some("5m" | "1h" | "default")) {
            return Err(Error::Refused(format!(
                "{runner} cache-ttl \"{}\": use 5m, 1h or default",
                value.unwrap_or_default()
            )));
        }
        if part == "workers" {
            value
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n >= 1)
                .ok_or_else(Self::wrong)?;
        }
        let current_src = {
            let file = DevHome::of(tools).join("state/sessions.json");
            let all = object(&file);
            let got = all
                .get(id)
                .or_else(|| all.get(key))
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            lane(&got, id).source
        };
        if part == "workflows" && value == Some("true") && current_src == Ok(Source::Antigravity) {
            return Err(Error::Refused(format!(
                "{runner} workflows: Antigravity does not use workflows"
            )));
        }
        if part == "runs_on"
            && value == Some("cloud")
            && matches!(current_src, Ok(Source::Antigravity | Source::Api))
        {
            return Err(Error::Refused(format!(
                "{runner} runs_on \"cloud\": only Claude subscription runs in the cloud"
            )));
        }
        let mut flipped_auto_scale = false;
        let said = Self::edit(tools, |all| {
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
            if part == "workers" && disable_auto_scale {
                flipped_auto_scale = all
                    .get("autoScaleWorkers")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                all.insert("autoScaleWorkers".into(), json!(false));
            }
            Some((format!("{runner} {part}"), was, after))
        })?;
        Ok(LaneEdit {
            said,
            flipped_auto_scale,
        })
    }

    pub fn set_workers(tools: &Path, runner: &str, workers: u32) -> Result<(), Error> {
        let value = workers.to_string();
        let edit = Self::lane_part(tools, runner, "workers", Some(&value), false)?;
        Self::tell(tools, false, edit.said);
        Ok(())
    }

    fn job_part(
        tools: &Path,
        key: &str,
        part: &str,
        value: &str,
    ) -> Result<Option<(String, String, String)>, Error> {
        if !JOB_SETTINGS.iter().any(|(k, ..)| *k == key) {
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

    fn job_source_part(
        tools: &Path,
        key: &str,
        word: &str,
        part: &str,
        value: &str,
    ) -> Result<Option<(String, String, String)>, Error> {
        let Some(step) = Step::ALL.into_iter().find(|step| step.word() == word) else {
            return Err(Error::Refused(format!("{key} {word}: unknown source")));
        };
        let ok = match part {
            "model" => model_ok(value),
            "effort" => JOB_EFFORTS.contains(&value),
            _ => false,
        };
        if !ok {
            return Err(Self::wrong());
        }
        if part == "model" {
            let listed = match step {
                Step::Agy(..) => {
                    let state = DevHome::of(tools).join("state");
                    let cat = agy::cached(
                        std::fs::read_to_string(state.join(agy::FILE))
                            .ok()
                            .as_deref(),
                    );
                    Chain::offers(&step, value, &cat)
                }
                _ => !Agy::is_gemini(value),
            };
            if !listed {
                return Err(Error::Refused(format!(
                    "{key} {word} model \"{value}\": {} does not list this model",
                    step.label()
                )));
            }
        } else if part == "effort" && matches!(step, Step::Agy(..)) {
            let state = DevHome::of(tools).join("state");
            let cat = agy::cached(
                std::fs::read_to_string(state.join(agy::FILE))
                    .ok()
                    .as_deref(),
            );
            let all = object(&state.join("sessions.json"));
            let (model, _) = job(&all, key).cell(word);
            if !agy_effort_allowed(&cat, &model, value) {
                return Err(Error::Refused(format!(
                    "{key} {word} effort \"{value}\": {model} does not take this effort"
                )));
            }
        }
        Self::edit(tools, |all| {
            let current = job(all, key);
            let (was_m, was_e) = current.cell(word);
            let was = if part == "model" {
                was_m.clone()
            } else {
                was_e.clone()
            };
            let mut now = all
                .get(key)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut sources = now
                .get("sources")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut cell = json!({
                "model": was_m,
                "effort": was_e,
            });
            cell[part] = json!(value);
            sources.insert(word.into(), cell);
            now.insert("sources".into(), Value::Object(sources));
            all.insert(key.into(), Value::Object(now));
            Some((format!("{key} {word} {part}"), was, value.into()))
        })
    }

    pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, Error> {
        let at = |i: usize| args.get(i).map(String::as_str);
        let mut flipped_auto_scale = false;
        let said = match at(0).unwrap_or("") {
            "keep-logs-days" => Self::keep_days(tools, at(1).unwrap_or(""))?,
            "auto-update" => Self::auto_update(tools, at(1).unwrap_or(""))?,
            "autoScaleWorkers" => Self::auto_scale_workers(tools, at(1).unwrap_or(""))?,
            "by-size" => Self::by_size_part(
                tools,
                at(1).unwrap_or(""),
                at(2).unwrap_or(""),
                at(3).unwrap_or(""),
                at(4).unwrap_or(""),
                at(5).unwrap_or(""),
            )?,
            job if JOB_SETTINGS.iter().any(|(k, ..)| *k == job) => {
                if let Some(value) = at(3) {
                    Self::job_source_part(
                        tools,
                        job,
                        at(1).unwrap_or(""),
                        at(2).unwrap_or(""),
                        value,
                    )?
                } else {
                    Self::job_part(tools, job, at(1).unwrap_or(""), at(2).unwrap_or(""))?
                }
            }
            runner => {
                let edit = Self::lane_part(tools, runner, at(1).unwrap_or(""), at(2), true)?;
                flipped_auto_scale = edit.flipped_auto_scale;
                edit.said
            }
        };
        Self::tell(tools, board, said);
        if flipped_auto_scale {
            Self::tell(
                tools,
                board,
                Some(("auto-scale workers".into(), "on".into(), "off".into())),
            );
        }
        Ok(String::new())
    }
}
