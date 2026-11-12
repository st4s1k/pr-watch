// `set-setting`: one runner setting changed in state/sessions.json (the devboard's presses run it), under the file's
// lock. Forms: `<runner> <part> [value]`; `<job> <model|effort|source> <value>`; `<job> when "<cron line>"` (the Jobs card's When: jobclock.rs; empty is off); `keep-logs-days <N>`: the days the dev logs' archive
// is kept (7 to 365); `by-size <plan|build> <S|M|L|XL> <effort>`: the effort an item of that size takes. It was
// runner/ts/tools/set-setting.mjs and settingwrite.mjs. The lane changed is written whole under its id; every other
// key stays as it is.
use super::files::{object, pretty, put_beside, say, who, with_lock};
use crate::reader::jobclock::{self, TIMED};
use crate::reader::settings::{by_size, job, lane, model_ok, LaneSet, Source, BY_SIZE_BUILD, BY_SIZE_PLAN, JOBS, JOB_EFFORTS, LANES, SIZE_EFFORTS};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"]; // a runner's name here, its row in LANES by place
const PARTS: [&str; 6] = ["plan.model", "plan.effort", "build.model", "build.effort", "workflows", "source"];
pub const SOURCES: [&str; 3] = ["subscription", "api", "antigravity"];
const SIZES: [&str; 4] = ["S", "M", "L", "XL"];
const KEEP_DAYS: i64 = 7;
const MAX_DAYS: i64 = 365;
pub const USAGE: &str = "usage: set-setting <runner|bugs|testfix|tools|refactor> \
<plan.model|plan.effort|build.model|build.effort|workflows|source> [value] | \
<groom|docsweep|doctor|triage> <model|effort|source> <value> | \
<groom|docsweep|release|tests|systems> when \"<cron line, empty for off>\" | keep-logs-days <7 to 365> | \
by-size <plan|build> <S|M|L|XL> <effort>";

/// The text of a known value, or its default
fn known(got: &Result<String, String>, default: &str) -> Value {
    json!(got.as_deref().unwrap_or(default))
}

/// A lane as the file holds it whole: each part checked, a part that is not right its default
fn lane_json(set: &LaneSet) -> Value {
    let source = match set.source {
        Ok(Source::Subscription) => "subscription",
        Ok(Source::Antigravity) => "antigravity",
        _ => "api",
    };
    json!({
        "plan": {"model": known(&set.plan.model, "opus"), "effort": known(&set.plan.effort, "by-size")},
        "build": {"model": known(&set.build.model, "sonnet"), "effort": known(&set.build.effort, "by-size")},
        "workflows": set.workflows,
        "source": source,
    })
}

/// The lane `part` set to `value`, by the rules that were changed() in devboard/hooks/settings.ts
fn changed(lane: &mut Value, part: &str, value: Option<&str>) {
    match part {
        "workflows" => {
            let now = value.map_or(lane["workflows"] != true, |v| v == "true");
            lane["workflows"] = json!(now);
        }
        "source" => {
            if let Some(v) = value.filter(|v| SOURCES.contains(v)) {
                lane["source"] = json!(v);
            }
        }
        _ => {
            let (stage, key) = part.split_once('.').unwrap_or((part, ""));
            if let Some(v) = value.filter(|v| !v.is_empty()) {
                lane[stage][key] = json!(v);
            }
        }
    }
}

/// A part as the words of queue.log have it: on or off for a switch, else the text
fn shown(lane: &Value, part: &str) -> String {
    let at = part.split('.').try_fold(lane, |o, k| o.get(k));
    match at {
        Some(Value::Bool(b)) => (if *b { "on" } else { "off" }).into(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => "undefined".into(),
    }
}

/// sessions.json changed by `change` (which gives the words for queue.log), under the lock, written whole
fn edit(tools: &Path, change: impl FnOnce(&mut Map<String, Value>) -> Option<(String, String, String)>) -> Result<Option<(String, String, String)>, String> {
    let file = tools.join("state/sessions.json");
    let lock = tools.join("state/sessions.json.lock");
    with_lock(&lock, || {
        let mut all = object(&file);
        let said = change(&mut all);
        put_beside(&file, &(pretty(&Value::Object(all)) + "\n")).map(|_| said)
    })?
}

/// queue.log: the setting's name, what it was and is, and who changed it
fn tell(tools: &Path, board: bool, said: Option<(String, String, String)>) {
    let Some((name, was, now)) = said.filter(|(_, was, now)| was != now) else { return };
    say(tools, &format!("setting: {name}: {was} → {now}, {}", who(board)));
}

fn keep_days(tools: &Path, text: &str) -> Result<Option<(String, String, String)>, String> {
    let days = text.parse::<i64>().ok().filter(|d| (KEEP_DAYS..=MAX_DAYS).contains(d)).ok_or(USAGE)?;
    edit(tools, |all| {
        let was = all.get("keepLogsDays").map_or(KEEP_DAYS.to_string(), |v| v.as_i64().map_or(v.to_string(), |n| n.to_string()));
        all.insert("keepLogsDays".into(), json!(days));
        Some(("days the logs are kept".into(), was, days.to_string()))
    })
}

fn by_size_cell(tools: &Path, stage: &str, size: &str, effort: &str) -> Result<Option<(String, String, String)>, String> {
    if !["plan", "build"].contains(&stage) || !SIZES.contains(&size) || !SIZE_EFFORTS.contains(&effort) {
        return Err(USAGE.into());
    }
    edit(tools, |all| {
        let rows = by_size(all);
        let row = |r: &std::collections::BTreeMap<String, Result<String, String>>, defaults: &[(&str, &str)]| -> Map<String, Value> {
            defaults.iter().map(|(s, d)| ((*s).to_string(), json!(r.get(*s).and_then(|e| e.as_deref().ok()).unwrap_or(d)))).collect()
        };
        let (mut plan, mut build) = (row(&rows.plan, &BY_SIZE_PLAN), row(&rows.build, &BY_SIZE_BUILD));
        let mine = if stage == "plan" { &mut plan } else { &mut build };
        let was = mine.insert(size.into(), json!(effort)).and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        all.insert("bySize".into(), json!({"plan": plan, "build": build}));
        Some((format!("by size {stage} {size}"), was, effort.into()))
    })
}

fn lane_part(tools: &Path, runner: &str, part: &str, value: Option<&str>) -> Result<Option<(String, String, String)>, String> {
    let at = RUNNERS.iter().position(|r| *r == runner);
    if at.is_none() || !PARTS.contains(&part) || (part != "workflows" && value.is_none_or(str::is_empty)) {
        return Err(USAGE.into());
    }
    let (key, id) = LANES[at.unwrap_or_default()];
    edit(tools, |all| {
        let got = all.get(id).or_else(|| all.get(key)).and_then(Value::as_object).cloned().unwrap_or_default();
        let mut now = Value::Object(got.clone()); // every key stays (refactor.builders too); the checked parts go over it
        for (part, value) in lane_json(&lane(&got, id)).as_object().into_iter().flatten() {
            now[part] = value.clone();
        }
        let was = shown(&now, part);
        changed(&mut now, part, value);
        let after = shown(&now, part);
        if !key.is_empty() && key != id {
            all.remove(key);
        }
        all.insert(id.into(), now);
        Some((format!("{runner} {part}"), was, after))
    })
}

fn job_part(tools: &Path, key: &str, part: &str, value: &str) -> Result<Option<(String, String, String)>, String> {
    if part == "when" {
        return when_part(tools, key, value);
    }
    if !JOBS.iter().any(|(k, ..)| *k == key) {
        return Err(USAGE.into()); // the release cut, the tests and the systems check have a When line only
    }
    let ok = match part {
        "model" => model_ok(value),
        "effort" => JOB_EFFORTS.contains(&value),
        "source" => SOURCES.contains(&value),
        _ => false,
    };
    if !ok {
        return Err(USAGE.into());
    }
    if (part, value) == ("source", "antigravity") {
        crate::reader::agy::mark_stale(&tools.join("state")); // its pickers list agy's models: the list is read again now
    }
    edit(tools, |all| {
        let mut without = all.clone();
        without.remove(key);
        let fallback = job(&without, key);
        let current = job(all, key);
        let source = match current.source.as_ref().or(fallback.source.as_ref()) {
            Ok(Source::Subscription) => "subscription",
            Ok(Source::Antigravity) => "antigravity",
            _ => "api",
        };
        let mut now = all.get(key).and_then(Value::as_object).cloned().unwrap_or_default(); // its `when` stays
        now.extend(json!({
            "model": current.model.as_deref().or(fallback.model.as_deref()).unwrap_or("opus"),
            "effort": current.effort.as_deref().or(fallback.effort.as_deref()).unwrap_or("high"),
            "source": source,
        }).as_object().cloned().unwrap_or_default());
        let was = shown(&Value::Object(now.clone()), part);
        now.insert(part.into(), json!(value));
        all.insert(key.into(), Value::Object(now));
        Some((format!("{key} {part}"), was, value.into()))
    })
}

/// The cron line of a timed job (`when`): a line croner reads, or empty for Off; a line it refuses stays unwritten and the old one stays
fn when_part(tools: &Path, key: &str, value: &str) -> Result<Option<(String, String, String)>, String> {
    if !TIMED.iter().any(|(k, _)| *k == key) {
        return Err(USAGE.into());
    }
    jobclock::parse(value).map_err(|why| format!("{key} when \"{value}\": {why}"))?;
    edit(tools, |all| {
        let was = jobclock::line_in(&serde_json::to_string(all).unwrap_or_default(), key);
        let mut now = all.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
        now.insert("when".into(), json!(value.trim()));
        all.insert(key.into(), Value::Object(now));
        Some((format!("{key} when"), was, value.trim().into()))
    })
}

pub fn run(tools: &Path, args: &[String], board: bool) -> Result<String, String> {
    let at = |i: usize| args.get(i).map(String::as_str);
    let said = match at(0).unwrap_or("") {
        "keep-logs-days" => keep_days(tools, at(1).unwrap_or(""))?,
        "by-size" => by_size_cell(tools, at(1).unwrap_or(""), at(2).unwrap_or(""), at(3).unwrap_or(""))?,
        job if JOBS.iter().any(|(k, ..)| *k == job) || TIMED.iter().any(|(k, _)| *k == job) => job_part(tools, job, at(1).unwrap_or(""), at(2).unwrap_or(""))?,
        runner => lane_part(tools, runner, at(1).unwrap_or(""), at(2))?,
    };
    tell(tools, board, said);
    Ok(String::new())
}
