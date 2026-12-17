use super::agy::{self, AgyCatalog};
use super::models::{self, ModelRow};
use super::sources::{default_equal, through_equal, EqualPair, Orders, Pool, Step, Way, NEON};
use super::{record, Kept};
use crate::cmds::files::{object, pretty, put_beside, with_lock};
use crate::session::chain::{Chain, ChainSources, OnGate, Take, WalkRule};
use crate::session::masters::{self, Masters};
use crate::session::pool::KeyRest;
use crate::session::Settings as SessionSettings;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) const LANES: [(&str, &str); 5] = [
    ("", "app"),
    ("bugs", "bugs"),
    ("testfix", "tests"),
    ("tools", "tools"),
    ("refactor", "refactor"),
];
pub const JOBS: [(&str, &str, &str); 8] = [
    ("groom", "Groom", "plan"),
    ("dig", "Dig", "plan"),
    ("docsweep", "Docs sweep, release", "build"),
    ("docsfull", "Docs sweep, full", "build"),
    ("doctor", "Doctors", "plan"),
    ("triage", "Errors triage", "plan"),
    ("finder", "Refactor finder", "plan"),
    ("optimizer", "Optimizer", "plan"),
];
pub const JOB_SETTINGS: [(&str, &str, &str); 10] = [
    ("groom", "Groom", "plan"),
    ("dig", "Dig", "plan"),
    ("docsweep", "Docs sweep, release", "build"),
    ("docsfull", "Docs sweep, full", "build"),
    ("doctor", "Doctors", "plan"),
    ("triage", "Errors triage", "plan"),
    ("finder", "Refactor finder", "plan"),
    ("optimizer", "Optimizer", "plan"),
    ("retry", "Retry", "build"),
    ("queue-add", "Queue proposal", "plan"),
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SizeRow {
    pub size: &'static str,
    pub model: &'static str,
    pub effort: &'static str,
}

pub type SizeDefaults = [SizeRow];
pub const BY_SIZE_PLAN: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: "sonnet",
        effort: "medium",
    },
    SizeRow {
        size: "M",
        model: "opus",
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "opus",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: "fable",
        effort: "high",
    },
];
pub const BY_SIZE_BUILD: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: "sonnet",
        effort: "low",
    },
    SizeRow {
        size: "M",
        model: "sonnet",
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "sonnet",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: "opus",
        effort: "high",
    },
];
pub const BY_SIZE_REVIEW: [SizeRow; 3] = [
    SizeRow {
        size: "M",
        model: "opus",
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "opus",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: "fable",
        effort: "high",
    },
];
const LANE_DEFAULTS: [(&str, [&str; 4]); 5] = [
    ("app", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("bugs", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("tests", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("tools", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("refactor", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
];
const FILE: &str = "state/sessions.json";

pub fn review_model(m: &str) -> bool {
    let m = m.to_lowercase();
    !m.contains("sonnet") && !m.contains("haiku")
}

const GEMINI_SUBSCRIPTION_PLAN: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: NEON,
        effort: "low",
    },
    SizeRow {
        size: "M",
        model: NEON,
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: NEON,
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: NEON,
        effort: "xhigh",
    },
];
const GEMINI_SUBSCRIPTION_BUILD: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: NEON,
        effort: "low",
    },
    SizeRow {
        size: "M",
        model: NEON,
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "gemini-pro-orchestrator-neon",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: NEON,
        effort: "high",
    },
];
const GEMINI_SUBSCRIPTION_REVIEW: [SizeRow; 3] = [
    SizeRow {
        size: "M",
        model: NEON,
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: NEON,
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: NEON,
        effort: "xhigh",
    },
];

pub fn by_size_defaults(stage: &str) -> &'static SizeDefaults {
    match stage {
        "plan" => &BY_SIZE_PLAN,
        "build" => &BY_SIZE_BUILD,
        _ => &BY_SIZE_REVIEW,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCell {
    pub size: &'static str,
    pub model: String,
    pub effort: String,
}

pub type SourceCells = Vec<SourceCell>;

pub fn agy_claude_model(alias: &str) -> &str {
    match alias {
        "sonnet" => "claude-sonnet-5-5",
        "opus" | "fable" => "claude-opus-5-5",
        other => other,
    }
}

pub fn agy_claude_effort(effort: &str) -> &str {
    match effort {
        "default" | "max" => "high",
        other => other,
    }
}

pub fn source_defaults(word: &str, stage: &str) -> SourceCells {
    let own = |rows: &SizeDefaults| -> SourceCells {
        rows.iter()
            .map(|row| SourceCell {
                size: row.size,
                model: row.model.to_string(),
                effort: row.effort.to_string(),
            })
            .collect()
    };
    match Step::parse(word) {
        Some(Step::Agy(Pool::Claude, _)) => by_size_defaults(stage)
            .iter()
            .map(|row| SourceCell {
                size: row.size,
                model: agy_claude_model(row.model).to_string(),
                effort: agy_claude_effort(row.effort).to_string(),
            })
            .collect(),
        Some(Step::Agy(Pool::Gemini, Way::Subscription)) => own(match stage {
            "plan" => &GEMINI_SUBSCRIPTION_PLAN,
            "build" => &GEMINI_SUBSCRIPTION_BUILD,
            _ => &GEMINI_SUBSCRIPTION_REVIEW,
        }),
        Some(Step::Agy(Pool::Gemini, Way::Api)) => by_size_defaults(stage)
            .iter()
            .map(|row| {
                let (model, effort) = through_equal(&default_equal(), row.model, row.effort);
                SourceCell {
                    size: row.size,
                    model,
                    effort,
                }
            })
            .collect(),
        _ => own(by_size_defaults(stage)),
    }
}

fn is_gemini(word: &str) -> bool {
    matches!(Step::parse(word), Some(Step::Agy(Pool::Gemini, _)))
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
    #[serde(default)]
    pub cache_ttl: Option<String>,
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
    #[serde(default)]
    pub cells: BTreeMap<String, Stage>,
}

impl JobSet {
    pub fn cell(&self, word: &str) -> (String, String) {
        let Some(stage) = self.cells.get(word) else {
            return (
                self.model.as_deref().unwrap_or("").to_string(),
                self.effort.as_deref().unwrap_or("").to_string(),
            );
        };
        (
            stage.model.as_deref().unwrap_or("").to_string(),
            stage.effort.as_deref().unwrap_or("").to_string(),
        )
    }

    pub fn cells(&self) -> Vec<(Step, SessionSettings)> {
        Step::ALL
            .iter()
            .map(|step| {
                let (model, effort) = self.cell(step.word());
                (
                    *step,
                    SessionSettings {
                        model,
                        effort,
                        flows: String::new(),
                    },
                )
            })
            .collect()
    }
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

    pub fn resolved(
        &self,
        sizes: &BySizes,
        word: &str,
        stage: &str,
        size: &str,
    ) -> (String, String) {
        let part = if stage == "plan" {
            &self.plan
        } else {
            &self.build
        };
        let (model, effort) = sizes.cell(word, stage, size);
        if stage == "review" || is_gemini(word) {
            return (model, effort);
        }
        let own = |got: &Known, from_size: String| match got.as_deref() {
            Ok(v) if v != BY_SIZE => v.to_string(),
            _ => from_size,
        };
        (own(&part.model, model), own(&part.effort, effort))
    }

    pub fn cells(&self, sizes: &BySizes, stage: &str, size: &str) -> Vec<(Step, SessionSettings)> {
        Step::ALL
            .iter()
            .map(|step| {
                let (model, effort) = self.resolved(sizes, step.word(), stage, size);
                (
                    *step,
                    SessionSettings {
                        model,
                        effort,
                        flows: String::new(),
                    },
                )
            })
            .collect()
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

    pub fn defaults_of(word: &str) -> BySize {
        table_of(&Map::new(), word)
    }

    pub fn red(why: &str, word: &str) -> BySize {
        let stage = Stage {
            model: Err(why.to_string()),
            effort: Err(why.to_string()),
        };
        let row = |name: &str| {
            source_defaults(word, name)
                .into_iter()
                .map(|cell| (cell.size.to_string(), stage.clone()))
                .collect()
        };
        BySize {
            plan: row("plan"),
            build: row("build"),
            review: row("review"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BySizes {
    pub tables: BTreeMap<String, BySize>,
}

impl BySizes {
    pub fn table(&self, word: &str) -> BySize {
        self.tables
            .get(word)
            .cloned()
            .unwrap_or_else(|| BySize::defaults_of(word))
    }

    pub fn stage(&self, word: &str, stage: &str, size: &str) -> Option<Stage> {
        self.tables.get(word)?.row(stage).get(size).cloned()
    }

    pub fn cell(&self, word: &str, stage: &str, size: &str) -> (String, String) {
        let defaults = source_defaults(word, stage);
        let of = |size: &str| defaults.iter().find(|cell| cell.size == size);
        let SourceCell {
            size,
            model,
            effort,
        } = of(size)
            .or_else(|| of("M"))
            .or_else(|| defaults.first())
            .cloned()
            .unwrap_or(SourceCell {
                size: "M",
                model: String::new(),
                effort: String::new(),
            });
        let saved = self.stage(word, stage, size);
        let own = |got: Option<&Known>, default: String| {
            got.and_then(|k| k.as_deref().ok())
                .map_or(default, str::to_string)
        };
        (
            own(saved.as_ref().map(|s| &s.model), model),
            own(saved.as_ref().map(|s| &s.effort), effort),
        )
    }

    pub fn red(why: &str) -> BySizes {
        BySizes {
            tables: Step::ALL
                .iter()
                .map(|step| (step.word().to_string(), BySize::red(why, step.word())))
                .collect(),
        }
    }
}

impl Default for BySizes {
    fn default() -> Self {
        BySizes {
            tables: Step::ALL
                .iter()
                .map(|step| (step.word().to_string(), BySize::defaults_of(step.word())))
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    pub lanes: BTreeMap<String, LaneSet>,
    #[serde(default)]
    pub jobs: BTreeMap<String, JobSet>,
    pub by_size: BySizes,
    #[serde(default)]
    pub on: Masters,
    #[serde(default)]
    pub on_unread: Option<String>,
    #[serde(default = "on")]
    pub auto_update: bool,
    #[serde(default)]
    pub auto_scale_workers: bool,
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
    #[serde(default)]
    pub quota: Option<super::quota::Quota>,
    #[serde(default)]
    pub held: Held,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct HeldPool {
    pub step: Step,
    #[serde(default)]
    pub goes_on: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub week_full: bool,
    pub pools: Vec<HeldPool>,
}

impl Held {
    pub fn holds(&self, step: Step) -> bool {
        self.pools.iter().any(|p| p.step == step)
    }

    pub fn paused(&self, step: Step) -> Option<Option<i64>> {
        self.pools
            .iter()
            .find(|p| p.step == step)
            .map(|p| p.goes_on)
    }
}

impl Default for Settings {
    fn default() -> Self {
        let empty = Map::new();
        Settings {
            lanes: LANES
                .iter()
                .map(|(key, id)| ((*key).to_string(), lane(&empty, id)))
                .collect(),
            jobs: JOB_SETTINGS
                .iter()
                .map(|(key, ..)| ((*key).to_string(), job(&empty, key)))
                .collect(),
            by_size: BySizes::default(),
            on: Masters::default(),
            on_unread: None,
            auto_update: true,
            auto_scale_workers: false,
            rests: BTreeMap::new(),
            used_up: Ok(None),
            antigravity_off_at: Ok(None),
            models: vec![],
            agy: AgyCatalog::default(),
            orders: Orders::defaults(),
            orders_unread: None,
            quota: None,
            held: Held::default(),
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

fn cache_ttl(got: &Map<String, Value>) -> Option<String> {
    field(got, "cache-ttl")
        .and_then(Value::as_str)
        .filter(|v| matches!(*v, "5m" | "1h"))
        .map(str::to_string)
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
        cache_ttl: cache_ttl(got),
    }
}

fn cells(got: &Map<String, Value>, stage: &str, word: &str) -> BTreeMap<String, Stage> {
    let one = |cell: &SourceCell| {
        let SourceCell {
            size,
            model,
            effort,
        } = cell;
        let cell = match got.get(*size) {
            Some(Value::Object(cell)) => cell.clone(),
            Some(old) => Map::from_iter([("effort".to_string(), old.clone())]),
            None => Map::new(),
        };
        let who = format!("by size {word} {stage} {size}");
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
    source_defaults(word, stage).iter().map(one).collect()
}

fn table_of(got: &Map<String, Value>, word: &str) -> BySize {
    if !["plan", "build", "review"]
        .iter()
        .any(|key| got.contains_key(*key))
    {
        let empty = Map::new();
        return BySize {
            plan: cells(got, "plan", word),
            build: cells(&empty, "build", word),
            review: cells(&empty, "review", word),
        };
    }
    let row = |stage| cells(&record(got.get(stage)), stage, word);
    BySize {
        plan: row("plan"),
        build: row("build"),
        review: row("review"),
    }
}

pub(crate) fn by_size(all: &Map<String, Value>) -> BySizes {
    let got = record(all.get("bySize"));
    let per_source = Step::ALL.iter().any(|step| got.contains_key(step.word()));
    let tables = Step::ALL
        .iter()
        .map(|step| {
            let word = step.word();
            let one = if per_source {
                record(got.get(word))
            } else if *step == Step::Subscription {
                got.clone()
            } else {
                Map::new()
            };
            (word.to_string(), table_of(&one, word))
        })
        .collect();
    BySizes { tables }
}

fn table_json(table: &BySize, word: &str) -> Value {
    let row = |stage: &str| -> Map<String, Value> {
        source_defaults(word, stage)
            .into_iter()
            .map(
                |SourceCell {
                     size,
                     model,
                     effort,
                 }| {
                    let saved = table.row(stage).get(size);
                    let pick = |got: Option<&Known>, default: String| {
                        got.and_then(|k| k.as_deref().ok())
                            .map_or(default, str::to_string)
                    };
                    (
                        size.to_string(),
                        json!({
                            "model": pick(saved.map(|s| &s.model), model),
                            "effort": pick(saved.map(|s| &s.effort), effort),
                        }),
                    )
                },
            )
            .collect()
    };
    json!({"plan": row("plan"), "build": row("build"), "review": row("review")})
}

pub fn sizes_json(sizes: &BySizes) -> Value {
    Value::Object(
        Step::ALL
            .iter()
            .map(|step| {
                let word = step.word();
                (word.to_string(), table_json(&sizes.table(word), word))
            })
            .collect(),
    )
}

pub fn move_tables(state: &Path, equal: &[EqualPair]) {
    let file = state.join("sessions.json");
    let lock = state.join("sessions.json.lock");
    let _ = with_lock(&lock, || {
        let mut all = object(&file);
        let got = record(all.get("bySize"));
        if !all.contains_key("bySize") || Step::ALL.iter().any(|step| got.contains_key(step.word()))
        {
            return;
        }
        let old = table_of(&got, Step::Subscription.word());
        let through = |stage: &str| -> BTreeMap<String, Stage> {
            old.row(stage)
                .iter()
                .map(|(size, cell)| {
                    let mapped = match (cell.model.as_deref(), cell.effort.as_deref()) {
                        (Ok(model), Ok(effort)) => {
                            let (model, effort) = through_equal(equal, model, effort);
                            Stage {
                                model: Ok(model),
                                effort: Ok(effort),
                            }
                        }
                        _ => cell.clone(),
                    };
                    (size.clone(), mapped)
                })
                .collect()
        };
        let gemini = BySize {
            plan: through("plan"),
            build: through("build"),
            review: through("review"),
        };
        let tables = Step::ALL
            .iter()
            .map(|step| {
                let table = if is_gemini(step.word()) {
                    gemini.clone()
                } else {
                    old.clone()
                };
                (step.word().to_string(), table)
            })
            .collect();
        all.insert("bySize".into(), sizes_json(&BySizes { tables }));
        let _ = put_beside(&file, &(pretty(&Value::Object(all)) + "\n"));
    });
}

pub(crate) fn job(all: &Map<String, Value>, key: &str) -> JobSet {
    const FABLE_HIGH: (&str, &str) = ("fable", "high");
    let sizes = by_size(all);
    let app = lane(&record(all.get("app").or_else(|| all.get(""))), "app");
    let stage_name = JOB_SETTINGS
        .iter()
        .find(|(k, ..)| *k == key)
        .map_or("plan", |(.., s)| *s);
    let (stage_model, stage_effort) =
        app.resolved(&sizes, Step::Subscription.word(), stage_name, "M");
    let (default_model, default_effort) = match key {
        "groom" | "finder" | "optimizer" => FABLE_HIGH,
        "dig" | "retry" => ("opus", "high"),
        "queue-add" => ("sonnet", "low"),
        _ => (stage_model.as_str(), stage_effort.as_str()),
    };
    let got = record(all.get(key));
    let src = if JOB_SETTINGS.iter().any(|(k, ..)| *k == key) && field(&got, "source").is_some() {
        source(&got, key).map_err(|why| why.to_string())
    } else {
        Ok(Source::Order)
    };
    let model = known(
        &got,
        "model",
        &format!("{key} model"),
        model_ok,
        default_model,
    )
    .map_err(|why| why.to_string());
    let effort = known(
        &got,
        "effort",
        &format!("{key} effort"),
        |e| JOB_EFFORTS.contains(&e),
        default_effort,
    )
    .map_err(|why| why.to_string());
    let saved_sources = record(got.get("sources"));
    let claude_model = model.as_deref().unwrap_or(default_model);
    let claude_effort = effort.as_deref().unwrap_or(default_effort);
    let cells = Step::ALL
        .iter()
        .map(|step| {
            let word = step.word();
            let (def_m, def_e) = if is_gemini(word) {
                sizes.cell(word, stage_name, "M")
            } else if matches!(step, Step::Agy(Pool::Claude, _)) {
                (
                    agy_claude_model(claude_model).to_string(),
                    agy_claude_effort(claude_effort).to_string(),
                )
            } else {
                (claude_model.to_string(), claude_effort.to_string())
            };
            let cell = record(saved_sources.get(word));
            let read = Stage {
                model: known(
                    &cell,
                    "model",
                    &format!("{key} {word} model"),
                    model_ok,
                    &def_m,
                )
                .map_err(|why| why.to_string()),
                effort: known(
                    &cell,
                    "effort",
                    &format!("{key} {word} effort"),
                    |e| JOB_EFFORTS.contains(&e),
                    &def_e,
                )
                .map_err(|why| why.to_string()),
            };
            (word.to_string(), read)
        })
        .collect();
    JobSet {
        model,
        effort,
        source: src,
        cells,
    }
}

fn sessions_json(
    kept: &mut Kept,
    state: &Path,
) -> (BTreeMap<String, LaneSet>, BTreeMap<String, JobSet>, BySizes) {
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
            cache_ttl: None,
        };
        let lanes = LANES
            .iter()
            .map(|(key, _)| ((*key).to_string(), lane.clone()))
            .collect();
        let bad_cells = Step::ALL
            .iter()
            .map(|step| (step.word().to_string(), stage.clone()))
            .collect();
        let bad_job = JobSet {
            model: Err(why.clone()),
            effort: Err(why.clone()),
            source: Err(why.clone()),
            cells: bad_cells,
        };
        let jobs = JOB_SETTINGS
            .iter()
            .map(|(key, ..)| ((*key).to_string(), bad_job.clone()))
            .collect();
        (lanes, jobs, BySizes::red(&why))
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
            let jobs = JOB_SETTINGS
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

fn week_full(kept: &mut Kept, state: &Path) -> bool {
    kept.read(&state.join(".progress-usage"))
        .and_then(|text| {
            serde_json::from_str::<Result<crate::cmds::usage::figures::Figures, String>>(&text).ok()
        })
        .and_then(Result::ok)
        .is_some_and(|line| line.week_used.unwrap_or(line.week) >= 100.0)
}

fn gate_pools(kept: &mut Kept, state: &Path) -> Vec<HeldPool> {
    let now = jiff::Zoned::now();
    kept.json(&state.join("gate-pools.json"))
        .and_then(|v| v.as_object().cloned())
        .map(|pools| {
            pools
                .iter()
                .filter(|(_, held)| super::gateheld::GateHeld::lasts(held, &now))
                .filter_map(|(word, held)| {
                    let step = Step::parse(word)?;
                    let goes_on = held
                        .get("goes_on")
                        .and_then(Value::as_str)
                        .and_then(super::holds::iso)
                        .map(jiff::Timestamp::as_second);
                    Some(HeldPool { step, goes_on })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn read(kept: &mut Kept, state: &Path, sessions: &Path, home: &Path) -> Settings {
    let (lanes, jobs, by_size) = sessions_json(kept, state);
    let (orders, orders_unread) =
        Orders::of_text(kept.read(&state.join(super::sources::FILE)).as_deref());
    let (on, on_unread) = Masters::of_text(
        kept.read(&state.join(masters::FILE)).as_deref(),
        (
            kept.read(&state.join("api-key.on")).is_some(),
            kept.read(&state.join("antigravity.on")).is_some(),
        ),
    );
    let models_read = kept.read(&state.join(agy::FILE));
    let sessions_file = kept.json(&state.join("sessions.json"));
    Settings {
        lanes,
        jobs,
        by_size,
        on,
        on_unread,
        auto_update: sessions_file
            .as_ref()
            .and_then(|j| j.get("autoUpdate")?.as_bool())
            .unwrap_or(true),
        auto_scale_workers: sessions_file
            .as_ref()
            .and_then(|j| j.get("autoScaleWorkers")?.as_bool())
            .unwrap_or(false),
        rests: rests(kept, state),
        used_up: used_up(kept, state).map_err(|why| why.to_string()),
        antigravity_off_at: off_at(kept, state).map_err(|why| why.to_string()),
        models: models::versions(kept, sessions, home),
        agy: agy::cached(models_read.as_deref()),
        orders,
        orders_unread,
        quota: super::quota::read(kept, state),
        held: Held {
            week_full: week_full(kept, state),
            pools: gate_pools(kept, state),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedBuild {
    pub step: Step,
    pub has_fallback: bool,
    pub model: String,
    pub effort: String,
    pub cloud: bool,
}

impl Settings {
    pub fn rest_of(&self, step: Step) -> Rest {
        self.rests.get(step.word()).cloned().unwrap_or_default()
    }

    pub fn build_step(
        &self,
        lane_key: &str,
        size: Option<super::items::Size>,
        now: jiff::Timestamp,
    ) -> Result<ResolvedBuild, Error> {
        let Some(size) = size else {
            return Err(Error::Unread("No size on this item.".to_string()));
        };
        let key = if lane_key == "queue" { "" } else { lane_key };
        let Some(lane) = self.lanes.get(key) else {
            return Err(Error::Unread(format!("No settings for lane {lane_key}.")));
        };
        let pick = lane.source.clone().map_err(Error::Unread)?;
        if pick == Source::Order {
            if let Some(why) = &self.orders_unread {
                return Err(Error::Unread(why.clone()));
            }
        }
        let size_word = size.word();
        let (step, has_fallback) = self.first_step(lane_key, "build", size_word, now);
        let word = step.word();
        let gemini = is_gemini(word);
        if !gemini {
            lane.build
                .model
                .as_ref()
                .map_err(|why| Error::Unread(why.clone()))?;
            lane.build
                .effort
                .as_ref()
                .map_err(|why| Error::Unread(why.clone()))?;
        }
        let needs_model = gemini || lane.build.model.as_deref() == Ok(BY_SIZE);
        let needs_effort = gemini || lane.build.effort.as_deref() == Ok(BY_SIZE);
        if let Some(cell) = self.by_size.stage(word, "build", size_word) {
            if needs_model {
                cell.model
                    .as_ref()
                    .map_err(|why| Error::Unread(why.clone()))?;
            }
            if needs_effort {
                cell.effort
                    .as_ref()
                    .map_err(|why| Error::Unread(why.clone()))?;
            }
        }
        let (model, effort) = lane.resolved(&self.by_size, word, "build", size_word);
        if model.is_empty() || effort.is_empty() {
            return Err(Error::Unread("Build settings were not read.".to_string()));
        }
        Ok(ResolvedBuild {
            step,
            has_fallback,
            model,
            effort,
            cloud: step == Step::Subscription && matches!(lane.runs_on, Ok(RunsWhere::Cloud)),
        })
    }

    fn chain_of(
        &self,
        pick: Source,
        stage: &str,
        base: &SessionSettings,
        cells: &[(Step, SessionSettings)],
    ) -> Vec<Step> {
        let src = ChainSources {
            order: self.orders.of(stage),
            pinned: self.orders.pinned,
            cat: &self.agy,
            cells,
            keys: self.agy.keys,
        };
        Chain::of(&src, pick, self.on, base)
    }

    fn fallback_step(&self, pick: Source) -> Step {
        if pick == Source::Order {
            self.orders.pinned.unwrap_or(Step::Subscription)
        } else {
            Step::Subscription
        }
    }

    fn step_ready(&self, step: Step, now: jiff::Timestamp) -> bool {
        let now_sec = now.as_second();
        match step {
            Step::Api => {
                self.on.is_on(step) && !matches!(self.used_up, Ok(Some(at)) if now_sec < at + 3600)
            }
            Step::Agy(..) => {
                self.on.is_on(step)
                    && self.rest_of(step).ahead(now_sec).is_none()
                    && !self.quota.as_ref().is_some_and(|q| {
                        crate::session::quota::PoolQuota::step_exhausted_at(q, step, now)
                    })
            }
            Step::Subscription => self.on.is_on(step),
        }
    }

    pub fn first_step_for(
        &self,
        pick: Source,
        stage: &str,
        base: &SessionSettings,
        cells: &[(Step, SessionSettings)],
        now: jiff::Timestamp,
    ) -> (Step, bool) {
        self.first_of(
            &self.chain_of(pick, stage, base, cells),
            now,
            true,
            self.fallback_step(pick),
        )
    }

    fn week_skipped(&self, steps: &[Step], step: Step) -> bool {
        step == Step::Subscription && self.walk_rule().skips_subscription(steps)
    }

    fn walk_rule(&self) -> WalkRule {
        WalkRule {
            week_full: self.held.week_full,
            on_gate: OnGate::of(self.orders.gate_fallback),
            ..WalkRule::default()
        }
    }

    fn walk_first(&self, steps: &[Step], now: jiff::Timestamp) -> Option<Step> {
        let rule = self.walk_rule();
        let room = || {
            steps.iter().copied().find(|s| {
                s.paced()
                    && self.step_ready(*s, now)
                    && !self.week_skipped(steps, *s)
                    && !self.held.holds(*s)
            })
        };
        let mut gated = false;
        for &step in steps {
            if !self.step_ready(step, now) {
                continue;
            }
            match rule.take(steps, step, gated, room) {
                Take::Yes => return Some(step),
                Take::Skip => {}
                Take::Gated => gated = true,
                Take::Wait => return None,
            }
        }
        None
    }

    fn first_of(
        &self,
        steps: &[Step],
        now: jiff::Timestamp,
        walk: bool,
        fallback: Step,
    ) -> (Step, bool) {
        let ready = |step: &Step| self.step_ready(*step, now);
        let picked = if walk {
            self.walk_first(steps, now).or_else(|| {
                Chain::first_ready(steps, |step| {
                    ready(step) && !self.week_skipped(steps, *step)
                })
            })
        } else {
            Chain::first_ready(steps, ready)
        }
        .unwrap_or(fallback);
        let has_fallback = steps
            .iter()
            .skip_while(|s| **s != picked)
            .skip(1)
            .any(|s| *s != picked);
        (picked, has_fallback)
    }

    fn lane_pick(&self, lane_key: &str) -> Source {
        let key = if lane_key == "queue" { "" } else { lane_key };
        let is_job = JOBS.iter().any(|(k, ..)| *k == key);
        if is_job {
            self.jobs
                .get(key)
                .and_then(|j| j.source.as_ref().ok().copied())
                .unwrap_or_default()
        } else {
            self.lanes
                .get(key)
                .and_then(|l| l.source.as_ref().ok().copied())
                .unwrap_or_default()
        }
    }

    fn lane_chain(&self, lane_key: &str, stage: &str, size: &str) -> Vec<Step> {
        let key = if lane_key == "queue" { "" } else { lane_key };
        let is_job = JOBS.iter().any(|(k, ..)| *k == key);
        let pick = self.lane_pick(lane_key);
        let stage_key = if is_job {
            Chain::stage(key)
        } else {
            Chain::stage(stage)
        };
        let (base, cells) = if is_job {
            if let Some(j) = self.jobs.get(key) {
                let cells = j.cells();
                let row = cells
                    .iter()
                    .find_map(|(step, cell)| (*step == Step::Subscription).then(|| cell.clone()))
                    .unwrap_or_default();
                (row, cells)
            } else {
                (SessionSettings::default(), vec![])
            }
        } else if let Some(lane) = self.lanes.get(key) {
            let cells = lane.cells(&self.by_size, stage, size);
            let row = cells
                .iter()
                .find_map(|(step, cell)| (*step == Step::Subscription).then(|| cell.clone()))
                .unwrap_or_default();
            (row, cells)
        } else {
            (SessionSettings::default(), vec![])
        };
        self.chain_of(pick, stage_key, &base, &cells)
    }

    pub fn first_step(
        &self,
        lane_key: &str,
        stage: &str,
        size: &str,
        now: jiff::Timestamp,
    ) -> (Step, bool) {
        self.first_of(
            &self.lane_chain(lane_key, stage, size),
            now,
            true,
            self.fallback_step(self.lane_pick(lane_key)),
        )
    }

    pub fn first_step_open(
        &self,
        lane_key: &str,
        stage: &str,
        size: &str,
        now: jiff::Timestamp,
    ) -> (Step, bool) {
        self.first_of(
            &self.lane_chain(lane_key, stage, size),
            now,
            false,
            self.fallback_step(self.lane_pick(lane_key)),
        )
    }

    pub fn ready_steps(
        &self,
        lane_key: &str,
        stage: &str,
        size: &str,
        now: jiff::Timestamp,
    ) -> Vec<Step> {
        let mut steps = self.lane_chain(lane_key, stage, size);
        steps.retain(|step| self.step_ready(*step, now));
        steps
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
            for cell in j.cells.values() {
                bad.extend(
                    [&cell.model, &cell.effort]
                        .into_iter()
                        .filter_map(|k| k.as_ref().err()),
                );
            }
        }
        let sizes = self
            .by_size
            .tables
            .values()
            .flat_map(|table| [&table.plan, &table.build, &table.review]);
        for cell in sizes.flat_map(BTreeMap::values) {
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
        bad.extend(self.on_unread.as_ref());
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
