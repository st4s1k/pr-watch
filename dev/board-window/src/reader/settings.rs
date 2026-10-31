// The runners' session settings (state/sessions.json), the switches (api-key.on, antigravity.on, antigravity-until), the API
// credit's used-up time (state/api-credit.json) and the model rows, as one typed `Settings`. What is not right is an
// error with its file and value, drawn red where it belongs and counted in the header: never a default. What is missing
// is the runner's own default (runner/ts/settingsline.ts: plan Opus and build Sonnet, both by size; the API credit;
// workflows off). Twins of devboard/hooks/reader/sessionsettings.ts and apicredit.ts (the read in Rust, part 3).
use super::models::{self, ModelRow};
use super::{record, Kept};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// The runners' keys in the settings and the id each goes by in sessions.json
const LANES: [(&str, &str); 5] = [
    ("", "app"),
    ("bugs", "bugs"),
    ("testfix", "tests"),
    ("tools", "tools"),
    ("rust", "rust"),
];
const EFFORTS: [&str; 7] = [
    "default", "by-size", "low", "medium", "high", "xhigh", "max",
];
/// The efforts a size can take, and what each takes till set: medium for an S item, high for a larger one
const SIZE_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const BY_SIZE: [(&str, &str); 4] = [("S", "medium"), ("M", "high"), ("L", "high"), ("XL", "high")];
const FILE: &str = "state/sessions.json";

/// A value that is right, or why it is not: the file, what it is and its value in quotes
pub type Known = Result<String, String>;

/// What a runner's sessions run on
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum Source {
    Subscription,
    #[default]
    Api,
    Antigravity,
}

/// A session's model and effort
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stage {
    pub model: Known,
    pub effort: Known,
}

/// One runner's settings
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LaneSet {
    pub plan: Stage,
    pub build: Stage,
    pub workflows: bool,
    pub source: Result<Source, String>,
}

/// The runner's own defaults: a plan on Opus and a build on Sonnet, both by size, on the API credit
impl Default for LaneSet {
    fn default() -> Self {
        let stage = |model: &str| Stage { model: Ok(model.into()), effort: Ok("by-size".into()) };
        LaneSet { plan: stage("opus"), build: stage("sonnet"), workflows: false, source: Ok(Source::Api) }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    /// By the settings key: "" (the features runner), bugs, testfix, tools, rust
    pub lanes: BTreeMap<String, LaneSet>,
    /// The effort each item size takes: S, M, L, XL
    pub by_size: BTreeMap<String, Known>,
    pub api_credit: bool,
    pub antigravity_on: bool,
    /// When Antigravity's refusal wait ends (seconds since 1970); None for none
    pub antigravity_until: Result<Option<i64>, String>,
    /// When the API credit ran out ("HH:MM" here); None for never
    pub used_up: Result<Option<String>, String>,
    pub models: Vec<ModelRow>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lanes: LANES.iter().map(|(key, _)| ((*key).to_string(), LaneSet::default())).collect(),
            by_size: BY_SIZE.iter().map(|(size, effort)| ((*size).to_string(), Ok((*effort).to_string()))).collect(),
            api_credit: false,
            antigravity_on: false,
            antigravity_until: Ok(None),
            used_up: Ok(None),
            models: vec![],
        }
    }
}

/// A /config name: no space, nothing a shell would read
fn model_ok(m: &str) -> bool {
    (1..=40).contains(&m.len())
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._[]-".contains(c))
}

/// The value as text in the words of the red line: a string as it is, anything else as JSON
fn shown(v: &Value) -> String {
    v.as_str().map_or(v.to_string(), String::from)
}

/// A field that is there: a missing one and a null one are the same
fn field<'a>(one: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    one.get(key).filter(|v| !v.is_null())
}

/// The `key` of `one` when `ok` allows it, `default` when it is not there, else an error naming `who` and the value
fn known(one: &Map<String, Value>, key: &str, who: &str, ok: impl Fn(&str) -> bool, default: &str) -> Known {
    let Some(v) = field(one, key) else { return Ok(default.into()) };
    match v.as_str().filter(|s| ok(s)) {
        Some(s) => Ok(s.into()),
        None => Err(format!("{FILE}: {who} \"{}\" is not {}", shown(v), if key == "model" { "a model name" } else { "an effort" })),
    }
}

fn stage(got: Option<&Value>, who: &str, model: &str) -> Stage {
    let one = record(got);
    Stage {
        model: known(&one, "model", &format!("{who} model"), model_ok, model),
        effort: known(&one, "effort", &format!("{who} effort"), |e| EFFORTS.contains(&e), "by-size"),
    }
}

fn source(got: &Map<String, Value>, id: &str) -> Result<Source, String> {
    match field(got, "source") {
        Some(Value::String(s)) if s == "subscription" || s == "cloud" => Ok(Source::Subscription), // the cloud left the sources (2026-10-30)
        Some(Value::String(s)) if s == "api" => Ok(Source::Api),
        Some(Value::String(s)) if s == "antigravity" => Ok(Source::Antigravity),
        Some(v) => Err(format!("{FILE}: {id} source \"{}\" is not a source", shown(v))),
        None if field(got, "cloud") == Some(&Value::Bool(true)) => Ok(Source::Subscription), // cloud: true from before the sources
        None => Ok(Source::Api),
    }
}

fn lane(got: &Map<String, Value>, id: &str) -> LaneSet {
    let workflows = field(got, "workflows") == Some(&Value::Bool(true));
    let (plan, build) = if !got.contains_key("plan") && !got.contains_key("build") && (got.contains_key("model") || got.contains_key("effort")) {
        // from before the split: a plan on Opus and a build on its model ("default" is Sonnet), both by size
        let model = got.get("model").filter(|m| *m != "default");
        let mut one = Map::new();
        if let Some(m) = model {
            one.insert("model".into(), m.clone());
        }
        (stage(None, &format!("{id} plan"), "opus"), stage(Some(&Value::Object(one)), &format!("{id} build"), "sonnet"))
    } else {
        (stage(got.get("plan"), &format!("{id} plan"), "opus"), stage(got.get("build"), &format!("{id} build"), "sonnet"))
    };
    LaneSet { plan, build, workflows, source: source(got, id) }
}

/// What each item size takes, By size: sessions.json's top-level bySize, each size checked
fn by_size(all: &Map<String, Value>) -> BTreeMap<String, Known> {
    let got = record(all.get("bySize"));
    let one = |(size, default): &(&str, &str)| {
        let effort = known(&got, size, &format!("by size {size}"), |e| SIZE_EFFORTS.contains(&e), default);
        ((*size).to_string(), effort)
    };
    BY_SIZE.iter().map(one).collect()
}

/// sessions.json's lanes and sizes; a file that is no JSON, or no object, is an error in every model, effort and source
fn sessions_json(kept: &mut Kept, state: &Path) -> (BTreeMap<String, LaneSet>, BTreeMap<String, Known>) {
    let broken = |why: String| {
        let stage = Stage { model: Err(why.clone()), effort: Err(why.clone()) };
        let lane = LaneSet { plan: stage.clone(), build: stage, workflows: false, source: Err(why.clone()) };
        let lanes = LANES.iter().map(|(key, _)| ((*key).to_string(), lane.clone())).collect();
        let sizes = BY_SIZE.iter().map(|(size, _)| ((*size).to_string(), Err(why.clone()))).collect();
        (lanes, sizes)
    };
    let Some(text) = kept.read(&state.join("sessions.json")) else { return (Settings::default().lanes, Settings::default().by_size) };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(all)) => {
            let lanes = LANES.iter().map(|(key, id)| {
                let got = record(all.get(*id).or_else(|| all.get(*key)));
                ((*key).to_string(), lane(&got, id))
            });
            (lanes.collect(), by_size(&all))
        }
        Ok(_) => broken(format!("{FILE} is not an object")),
        Err(e) => broken(format!("{FILE} does not parse: {e}")),
    }
}

/// When Antigravity's refusal wait ends: Ok(None) when the file is missing, empty or 0
fn until(kept: &mut Kept, state: &Path) -> Result<Option<i64>, String> {
    let Some(text) = kept.read(&state.join("antigravity-until")) else { return Ok(None) };
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<i64>() {
        Ok(0) => Ok(None),
        Ok(n) => Ok(Some(n)),
        Err(_) => Err(format!("state/antigravity-until: \"{text}\" is not a number of seconds")),
    }
}

/// When the API credit ran out, as "HH:MM" on this Mac's clock; Ok(None) when it did not
fn used_up(kept: &mut Kept, state: &Path) -> Result<Option<String>, String> {
    let Some(json) = kept.json(&state.join("api-credit.json")) else { return Ok(None) };
    let Some(at) = json.get("used_up_at").filter(|v| !v.is_null()) else { return Ok(None) };
    match at.as_str().and_then(|t| t.parse::<jiff::Timestamp>().ok()) {
        Some(t) => Ok(Some(t.to_zoned(jiff::tz::TimeZone::system()).strftime("%H:%M").to_string())),
        None => Err(format!("state/api-credit.json: used_up_at \"{}\" is not a time", shown(at))),
    }
}

/// Everything Settings shows, from the files in `state`; `sessions` holds the answers (for the model rows), `home`
/// Claude Code's config folder
pub fn read(kept: &mut Kept, state: &Path, sessions: &Path, home: &Path) -> Settings {
    let (lanes, by_size) = sessions_json(kept, state);
    Settings {
        lanes,
        by_size,
        api_credit: kept.read(&state.join("api-key.on")).is_some(),
        antigravity_on: kept.read(&state.join("antigravity.on")).is_some(),
        antigravity_until: until(kept, state),
        used_up: used_up(kept, state),
        models: models::versions(kept, sessions, home),
    }
}

impl Settings {
    /// Every error in it, for the header's "N not read": the same words once
    pub fn unread(&self) -> Vec<String> {
        let mut bad: Vec<&String> = vec![];
        for l in self.lanes.values() {
            let known = [&l.plan.model, &l.plan.effort, &l.build.model, &l.build.effort];
            bad.extend(known.into_iter().filter_map(|k| k.as_ref().err()));
            bad.extend(l.source.as_ref().err());
        }
        bad.extend(self.by_size.values().filter_map(|k| k.as_ref().err()));
        bad.extend(self.antigravity_until.as_ref().err());
        bad.extend(self.used_up.as_ref().err());
        let mut lines: Vec<String> = vec![];
        for why in bad {
            let line = format!("Settings: {why}");
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        lines
    }
}
