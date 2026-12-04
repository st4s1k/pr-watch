use super::agy::{self, AgyCatalog};
use super::models::{self, ModelRow};
use super::sources::{Orders, Step};
use super::{record, Kept};
use crate::cmds::files::object;
use crate::session::pool::KeyRest;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) const LANES: [(&str, &str); 5] = [
    ("", "app"),
    ("bugs", "bugs"),
    ("testfix", "tests"),
    ("tools", "tools"),
    ("refactor", "refactor"),
];
pub const JOBS: [(&str, &str, &str); 7] = [
    ("groom", "Groom", "plan"),
    ("dig", "Dig", "plan"),
    ("docsweep", "Docs sweep, release", "build"),
    ("docsfull", "Docs sweep, full", "build"),
    ("doctor", "Doctors", "plan"),
    ("triage", "Errors triage", "plan"),
    ("finder", "Refactor finder", "plan"),
];
pub const TIMERS: [(&str, &str); 3] = [
    ("release", "Release cut"),
    ("tests", "Full suite"),
    ("systems", "Windows and Linux check"),
];
const EFFORTS: [&str; 7] = [
    "default", "by-size", "low", "medium", "high", "xhigh", "max",
];
pub const JOB_EFFORTS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
pub const SIZE_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
pub const BY_SIZE: &str = "by-size";
pub type SizeDefaults = [(&'static str, &'static str, &'static str)];
pub const BY_SIZE_PLAN: [(&str, &str, &str); 4] = [
    ("S", "sonnet", "medium"),
    ("M", "opus", "medium"),
    ("L", "opus", "high"),
    ("XL", "fable", "high"),
];
pub const BY_SIZE_BUILD: [(&str, &str, &str); 4] = [
    ("S", "sonnet", "low"),
    ("M", "sonnet", "medium"),
    ("L", "sonnet", "high"),
    ("XL", "opus", "high"),
];
pub const BY_SIZE_REVIEW: [(&str, &str, &str); 3] = [
    ("M", "opus", "medium"),
    ("L", "opus", "high"),
    ("XL", "fable", "high"),
];
const LANE_DEFAULTS: [(&str, [&str; 4]); 5] = [
    ("app", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("bugs", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("tests", ["sonnet", "medium", "sonnet", BY_SIZE]),
    ("tools", [BY_SIZE, BY_SIZE, "sonnet", BY_SIZE]),
    ("refactor", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
];
const FILE: &str = "state/sessions.json";

pub fn review_model(m: &str) -> bool {
    let m = m.to_lowercase();
    !m.contains("sonnet") && !m.contains("haiku")
}

pub fn by_size_defaults(stage: &str) -> &'static SizeDefaults {
    match stage {
        "plan" => &BY_SIZE_PLAN,
        "build" => &BY_SIZE_BUILD,
        _ => &BY_SIZE_REVIEW,
    }
}

pub(crate) fn cell_model(stage: &str, m: &str) -> bool {
    model_ok(m) && m != BY_SIZE && (stage != "review" || review_model(m))
}

pub type Known = Result<String, String>;
pub type Placed = Result<RunsWhere, String>;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum Source {
    #[default]
    Order,
    Subscription,
    Api,
    Antigravity,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum RunsWhere {
    #[default]
    Mac,
    Cloud,
}

impl RunsWhere {
    pub fn named(word: &str) -> Option<RunsWhere> {
        match word {
            "mac" => Some(RunsWhere::Mac),
            "cloud" => Some(RunsWhere::Cloud),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stage {
    pub model: Known,
    pub effort: Known,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LaneSet {
    pub plan: Stage,
    pub build: Stage,
    pub workflows: bool,
    pub source: Result<Source, String>,
    #[serde(default = "mac")]
    pub runs_on: Placed,
    #[serde(default = "one")]
    pub workers: u32,
}

fn one() -> u32 {
    1
}

fn mac() -> Placed {
    RunsWhere::named("mac").ok_or_else(|| "no place".to_string())
}

fn on() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JobSet {
    pub model: Known,
    pub effort: Known,
    pub source: Result<Source, String>,
}

impl Default for LaneSet {
    fn default() -> Self {
        lane(&Map::new(), LANE_DEFAULTS[0].0)
    }
}

impl LaneSet {
    pub fn in_file(file: &Path, env: &str) -> LaneSet {
        let all = object(file);
        let (key, id) = LANES
            .iter()
            .find(|(key, _)| *key == env)
            .copied()
            .unwrap_or(LANES[0]);
        lane(&record(all.get(id).or_else(|| all.get(key))), id)
    }

    pub fn resolved(&self, sizes: &BySize, stage: &str, size: &str) -> (String, String) {
        let part = if stage == "plan" {
            &self.plan
        } else {
            &self.build
        };
        let (model, effort) = sizes.cell(stage, size);
        let own = |got: &Known, from_size: String| match got.as_deref() {
            Ok(v) if v != BY_SIZE => v.to_string(),
            _ => from_size,
        };
        (own(&part.model, model), own(&part.effort, effort))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BySize {
    pub plan: BTreeMap<String, Stage>,
    pub build: BTreeMap<String, Stage>,
    #[serde(default)]
    pub review: BTreeMap<String, Stage>,
}

impl BySize {
    pub fn row(&self, stage: &str) -> &BTreeMap<String, Stage> {
        match stage {
            "plan" => &self.plan,
            "build" => &self.build,
            _ => &self.review,
        }
    }

    pub fn cell(&self, stage: &str, size: &str) -> (String, String) {
        let defaults = by_size_defaults(stage);
        let of = |size: &str| defaults.iter().find(|(s, ..)| *s == size);
        let (size, model, effort) = *of(size).or_else(|| of("M")).unwrap_or(&defaults[0]);
        let saved = self.row(stage).get(size);
        let own = |got: Option<&Known>, default: &str| {
            got.and_then(|k| k.as_deref().ok())
                .unwrap_or(default)
                .to_string()
        };
        (
            own(saved.map(|s| &s.model), model),
            own(saved.map(|s| &s.effort), effort),
        )
    }
}

impl Default for BySize {
    fn default() -> Self {
        let row = |stage| cells(&Map::new(), stage);
        BySize {
            plan: row("plan"),
            build: row("build"),
            review: row("review"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    pub lanes: BTreeMap<String, LaneSet>,
    #[serde(default)]
    pub jobs: BTreeMap<String, JobSet>,
    pub by_size: BySize,
    pub api_credit: bool,
    pub antigravity_on: bool,
    #[serde(default = "on")]
    pub auto_update: bool,
    #[serde(default)]
    pub rests: BTreeMap<String, Rest>,
    pub used_up: Result<Option<i64>, String>,
    pub antigravity_off_at: Result<Option<i64>, String>,
    pub models: Vec<ModelRow>,
    #[serde(default)]
    pub agy: AgyCatalog,
    #[serde(default)]
    pub orders: Orders,
    #[serde(default)]
    pub orders_unread: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let empty = Map::new();
        Settings {
            lanes: LANES
                .iter()
                .map(|(key, id)| ((*key).to_string(), lane(&empty, id)))
                .collect(),
            jobs: JOBS
                .iter()
                .map(|(key, ..)| ((*key).to_string(), job(&empty, key)))
                .collect(),
            by_size: BySize::default(),
            api_credit: false,
            antigravity_on: false,
            auto_update: true,
            rests: BTreeMap::new(),
            used_up: Ok(None),
            antigravity_off_at: Ok(None),
            models: vec![],
            agy: AgyCatalog::default(),
            orders: Orders::defaults(),
            orders_unread: None,
        }
    }
}

pub(crate) fn model_ok(m: &str) -> bool {
    (1..=40).contains(&m.len())
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._[]-".contains(c))
}

fn shown(v: &Value) -> String {
    v.as_str().map_or(v.to_string(), String::from)
}

fn field<'a>(one: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    one.get(key).filter(|v| !v.is_null())
}

fn known(
    one: &Map<String, Value>,
    key: &str,
    who: &str,
    ok: impl Fn(&str) -> bool,
    default: &str,
) -> Result<String, Error> {
    let Some(v) = field(one, key) else {
        return Ok(default.into());
    };
    match v.as_str().filter(|s| ok(s)) {
        Some(s) => Ok(s.into()),
        None => Err(Error::Unread(format!(
            "{FILE}: {who} \"{}\" is not {}",
            shown(v),
            if key == "model" {
                "a model name"
            } else {
                "an effort"
            }
        ))),
    }
}

fn stage(got: Option<&Value>, who: &str, model: &str, effort: &str) -> Stage {
    let one = record(got);
    Stage {
        model: known(&one, "model", &format!("{who} model"), model_ok, model)
            .map_err(|why| why.to_string()),
        effort: known(
            &one,
            "effort",
            &format!("{who} effort"),
            |e| EFFORTS.contains(&e),
            effort,
        )
        .map_err(|why| why.to_string()),
    }
}

fn source(got: &Map<String, Value>, id: &str) -> Result<Source, Error> {
    match field(got, "source") {
        Some(Value::String(s)) if s == "subscription" || s == "cloud" => Ok(Source::Subscription),
        Some(Value::String(s)) if s == "api" => Ok(Source::Api),
        Some(Value::String(s)) if s == "antigravity" => Ok(Source::Antigravity),
        Some(v) => Err(Error::Unread(format!(
            "{FILE}: {id} source \"{}\" is not a source",
            shown(v)
        ))),
        None if field(got, "cloud") == Some(&Value::Bool(true)) => Ok(Source::Subscription),
        None => Ok(Source::Order),
    }
}

fn runs_on(got: &Map<String, Value>, id: &str) -> Result<RunsWhere, Error> {
    let Some(v) = field(got, "runs_on") else {
        return Ok(RunsWhere::Mac);
    };
    v.as_str().and_then(RunsWhere::named).ok_or_else(|| {
        Error::Unread(format!(
            "{FILE}: {id} runs_on \"{}\" is not a place",
            shown(v)
        ))
    })
}

pub(crate) fn lane(got: &Map<String, Value>, id: &str) -> LaneSet {
    let workflows = field(got, "workflows") == Some(&Value::Bool(true));
    let [plan_model, plan_effort, build_model, build_effort] = LANE_DEFAULTS
        .iter()
        .find(|(lane, _)| *lane == id)
        .map_or(LANE_DEFAULTS[0].1, |(_, defaults)| *defaults);
    let flat = !got.contains_key("plan")
        && !got.contains_key("build")
        && (got.contains_key("model") || got.contains_key("effort"));
    let old = flat.then(|| {
        let mut one = Map::new();
        if let Some(m) = got.get("model").filter(|m| *m != "default") {
            one.insert("model".into(), m.clone());
        }
        Value::Object(one)
    });
    LaneSet {
        plan: stage(
            got.get("plan"),
            &format!("{id} plan"),
            plan_model,
            plan_effort,
        ),
        build: stage(
            old.as_ref().or_else(|| got.get("build")),
            &format!("{id} build"),
            build_model,
            build_effort,
        ),
        workflows,
        source: source(got, id).map_err(|why| why.to_string()),
        runs_on: runs_on(got, id).map_err(|why| why.to_string()),
        workers: crate::control::worker::LaneWorker::count(Some(&Value::Object(got.clone()))),
    }
}

fn cells(got: &Map<String, Value>, stage: &str) -> BTreeMap<String, Stage> {
    let one = |(size, model, effort): &(&str, &str, &str)| {
        let cell = match got.get(*size) {
            Some(Value::Object(cell)) => cell.clone(),
            Some(old) => Map::from_iter([("effort".to_string(), old.clone())]),
            None => Map::new(),
        };
        let who = format!("by size {stage} {size}");
        let read = Stage {
            model: known(
                &cell,
                "model",
                &format!("{who} model"),
                |m| cell_model(stage, m),
                model,
            )
            .map_err(|why| why.to_string()),
            effort: known(
                &cell,
                "effort",
                &format!("{who} effort"),
                |e| SIZE_EFFORTS.contains(&e),
                effort,
            )
            .map_err(|why| why.to_string()),
        };
        ((*size).to_string(), read)
    };
    by_size_defaults(stage).iter().map(one).collect()
}

pub(crate) fn by_size(all: &Map<String, Value>) -> BySize {
    let got = record(all.get("bySize"));
    if !["plan", "build", "review"]
        .iter()
        .any(|key| got.contains_key(*key))
    {
        return BySize {
            plan: cells(&got, "plan"),
            ..BySize::default()
        };
    }
    let row = |stage| cells(&record(got.get(stage)), stage);
    BySize {
        plan: row("plan"),
        build: row("build"),
        review: row("review"),
    }
}

pub(crate) fn job(all: &Map<String, Value>, key: &str) -> JobSet {
    const FABLE_HIGH: (&str, &str) = ("fable", "high");
    let app = lane(&record(all.get("app").or_else(|| all.get(""))), "app");
    let stage_name = JOBS
        .iter()
        .find(|(k, ..)| *k == key)
        .map_or("plan", |(.., s)| *s);
    let (stage_model, stage_effort) = app.resolved(&by_size(all), stage_name, "M");
    let (default_model, default_effort) = match key {
        "groom" | "finder" => FABLE_HIGH,
        "dig" => ("opus", "high"),
        _ => (stage_model.as_str(), stage_effort.as_str()),
    };
    let got = record(all.get(key));
    let src = if field(&got, "source").is_some() {
        source(&got, key).map_err(|why| why.to_string())
    } else {
        Ok(Source::Order)
    };
    JobSet {
        model: known(
            &got,
            "model",
            &format!("{key} model"),
            model_ok,
            default_model,
        )
        .map_err(|why| why.to_string()),
        effort: known(
            &got,
            "effort",
            &format!("{key} effort"),
            |e| JOB_EFFORTS.contains(&e),
            default_effort,
        )
        .map_err(|why| why.to_string()),
        source: src,
    }
}

fn sessions_json(
    kept: &mut Kept,
    state: &Path,
) -> (BTreeMap<String, LaneSet>, BTreeMap<String, JobSet>, BySize) {
    let broken = |why: String| {
        let stage = Stage {
            model: Err(why.clone()),
            effort: Err(why.clone()),
        };
        let lane = LaneSet {
            plan: stage.clone(),
            build: stage.clone(),
            workflows: false,
            source: Err(why.clone()),
            runs_on: Err(why.clone()),
            workers: 1,
        };
        let lanes = LANES
            .iter()
            .map(|(key, _)| ((*key).to_string(), lane.clone()))
            .collect();
        let bad_job = JobSet {
            model: Err(why.clone()),
            effort: Err(why.clone()),
            source: Err(why.clone()),
        };
        let jobs = JOBS
            .iter()
            .map(|(key, ..)| ((*key).to_string(), bad_job.clone()))
            .collect();
        let red = |stage_name| {
            by_size_defaults(stage_name)
                .iter()
                .map(|(size, ..)| ((*size).to_string(), stage.clone()))
                .collect()
        };
        (
            lanes,
            jobs,
            BySize {
                plan: red("plan"),
                build: red("build"),
                review: red("review"),
            },
        )
    };
    let Some(text) = kept.read(&state.join("sessions.json")) else {
        let def = Settings::default();
        return (def.lanes, def.jobs, def.by_size);
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(all)) => {
            let lanes = LANES.iter().map(|(key, id)| {
                let got = record(all.get(*id).or_else(|| all.get(*key)));
                ((*key).to_string(), lane(&got, id))
            });
            let jobs = JOBS
                .iter()
                .map(|(key, ..)| ((*key).to_string(), job(&all, key)));
            (lanes.collect(), jobs.collect(), by_size(&all))
        }
        Ok(_) => broken(format!("{FILE} is not an object")),
        Err(e) => broken(format!("{FILE} does not parse: {e}")),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Rest {
    pub until: Result<Option<i64>, String>,
    pub why: String,
}

impl Default for Rest {
    fn default() -> Rest {
        Rest {
            until: Ok(None),
            why: String::new(),
        }
    }
}

impl Rest {
    pub fn ahead(&self, now: i64) -> Option<i64> {
        self.until
            .clone()
            .ok()
            .flatten()
            .filter(|until| *until > now)
    }
}

fn rests(kept: &mut Kept, state: &Path) -> BTreeMap<String, Rest> {
    let rest_of = |kept: &mut Kept, step: Step| {
        let file = KeyRest::until_file(step);
        let until = kept
            .read(&state.join(&file))
            .map_or(Ok(None), |text| KeyRest::of_text(&text, &file))
            .map_err(|why| why.to_string());
        let why = kept
            .read(&state.join(KeyRest::why_file(step)))
            .map_or_else(String::new, |text| text.trim().to_string());
        Rest { until, why }
    };
    Step::AGY
        .iter()
        .map(|step| (step.word().to_string(), rest_of(kept, *step)))
        .collect()
}

fn used_up(kept: &mut Kept, state: &Path) -> Result<Option<i64>, Error> {
    let Some(json) = kept.json(&state.join("api-credit.json")) else {
        return Ok(None);
    };
    let Some(at) = json.get("used_up_at").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    match at.as_str().and_then(|t| t.parse::<jiff::Timestamp>().ok()) {
        Some(t) => Ok(Some(t.as_second())),
        None => Err(Error::Unread(format!(
            "state/api-credit.json: used_up_at \"{}\" is not a time",
            shown(at)
        ))),
    }
}

fn off_at(kept: &mut Kept, state: &Path) -> Result<Option<i64>, Error> {
    let Some(json) = kept.json(&state.join("antigravity-off.json")) else {
        return Ok(None);
    };
    let Some(at) = json.get("at").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    match at.as_str().and_then(|t| t.parse::<jiff::Timestamp>().ok()) {
        Some(t) => Ok(Some(t.as_second())),
        None => Err(Error::Unread(format!(
            "state/antigravity-off.json: at \"{}\" is not a time",
            shown(at)
        ))),
    }
}

pub fn read(kept: &mut Kept, state: &Path, sessions: &Path, home: &Path) -> Settings {
    let (lanes, jobs, by_size) = sessions_json(kept, state);
    let (orders, orders_unread) =
        Orders::of_text(kept.read(&state.join(super::sources::FILE)).as_deref());
    let antigravity_on = kept.read(&state.join("antigravity.on")).is_some();
    let models_read = kept.read(&state.join(agy::FILE));
    Settings {
        lanes,
        jobs,
        by_size,
        api_credit: kept.read(&state.join("api-key.on")).is_some(),
        antigravity_on,
        auto_update: kept
            .json(&state.join("sessions.json"))
            .and_then(|j| j.get("autoUpdate")?.as_bool())
            .unwrap_or(true),
        rests: rests(kept, state),
        used_up: used_up(kept, state).map_err(|why| why.to_string()),
        antigravity_off_at: off_at(kept, state).map_err(|why| why.to_string()),
        models: models::versions(kept, sessions, home),
        agy: agy::cached(models_read.as_deref()),
        orders,
        orders_unread,
    }
}

impl Settings {
    pub fn rest_of(&self, step: Step) -> Rest {
        self.rests.get(step.word()).cloned().unwrap_or_default()
    }

    pub fn unread(&self) -> Vec<String> {
        let mut bad: Vec<&String> = vec![];
        for l in self.lanes.values() {
            let known = [
                &l.plan.model,
                &l.plan.effort,
                &l.build.model,
                &l.build.effort,
            ];
            bad.extend(known.into_iter().filter_map(|k| k.as_ref().err()));
            bad.extend(l.source.as_ref().err());
            bad.extend(l.runs_on.as_ref().err());
        }
        for j in self.jobs.values() {
            bad.extend(
                [&j.model, &j.effort]
                    .into_iter()
                    .filter_map(|k| k.as_ref().err()),
            );
            bad.extend(j.source.as_ref().err());
        }
        let sizes = [
            &self.by_size.plan,
            &self.by_size.build,
            &self.by_size.review,
        ];
        for cell in sizes.into_iter().flat_map(BTreeMap::values) {
            bad.extend(
                [&cell.model, &cell.effort]
                    .into_iter()
                    .filter_map(|k| k.as_ref().err()),
            );
        }
        bad.extend(
            self.rests
                .values()
                .filter_map(|rest| rest.until.as_ref().err()),
        );
        bad.extend(self.used_up.as_ref().err());
        bad.extend(self.antigravity_off_at.as_ref().err());
        bad.extend(self.orders_unread.as_ref());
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
