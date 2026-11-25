// The runners' session settings (state/sessions.json), the switches (api-key.on, antigravity.on, antigravity-until), the API
// credit's used-up time (state/api-credit.json) and the model rows, as one typed `Settings`. What is not right is an
// error with its file and value, drawn red where it belongs and counted in the header: never a default. What is missing
// is the runner's own default (session/settingsline.rs, the runner's settings tool, reads the same file: plan Opus and build Sonnet, both by size; the API credit;
// workflows off). It was devboard/hooks/reader/sessionsettings.ts and apicredit.ts (the read in Rust, part 3).
use super::agy::{self, AgyCatalog};
use super::models::{self, ModelRow};
use super::sources::Orders;
use super::{record, Kept};
use crate::session::pool::Pool;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// The runners' keys in the settings and the id each goes by in sessions.json
pub(crate) const LANES: [(&str, &str); 5] = [
    ("", "app"),
    ("bugs", "bugs"),
    ("testfix", "tests"),
    ("tools", "tools"),
    ("refactor", "refactor"),
];
/// The background Claude jobs: each key in sessions.json, its name on the board, and the stage it borrows (the groom and the finder default to Fable high)
pub const JOBS: [(&str, &str, &str); 5] = [
    ("groom", "Groom", "plan"),
    ("docsweep", "Docs sweep", "build"),
    ("doctor", "Doctors", "plan"),
    ("triage", "Errors triage", "plan"),
    ("finder", "Refactor finder", "plan"),
];
/// The timers that are no Claude jobs, which have no model and no When: each key in sessions.json and its name on the board
pub const TIMERS: [(&str, &str); 3] = [
    ("release", "Release cut"),
    ("tests", "Full suite"),
    ("systems", "Windows and Linux check"),
];
const EFFORTS: [&str; 7] = [
    "default", "by-size", "low", "medium", "high", "xhigh", "max",
];
/// The efforts a job can take (EFFORTS less "by-size")
pub const JOB_EFFORTS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
/// The efforts a size can take
pub const SIZE_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// What each size takes till set: the Plan row and the Build row (an L or XL plan runs on Fable, settingsline.rs; the maintainer, 2026-11-10: "Fable high")
pub const BY_SIZE_PLAN: [(&str, &str); 4] = [
    ("S", "medium"),
    ("M", "high"),
    ("L", "high"),
    ("XL", "high"),
];
pub const BY_SIZE_BUILD: [(&str, &str); 4] = [
    ("S", "medium"),
    ("M", "medium"),
    ("L", "high"),
    ("XL", "xhigh"),
];
/// What an M, L or XL review takes till set: its model and effort (the review after a build is the runner's own step; an S item has none)
pub const BY_SIZE_REVIEW: [(&str, &str, &str); 3] = [
    ("M", "opus", "high"),
    ("L", "opus", "high"),
    ("XL", "opus", "high"),
];
const FILE: &str = "state/sessions.json";

/// A model a review may run on: never Sonnet or Haiku (the maintainer, 2026-10-15: a build on a cheaper model must not review on it)
pub fn review_model(m: &str) -> bool {
    let m = m.to_lowercase();
    !m.contains("sonnet") && !m.contains("haiku")
}

/// A value that is right, or the reason it is not: the file, what it is and its value in quotes
pub type Known = Result<String, String>;

/// What a runner's sessions run on
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum Source {
    /// Follows the Sources table (no `source` key in the file)
    #[default]
    Order,
    Subscription,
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
    #[serde(default = "one")]
    pub builders: u32, // how many builders the lane runs (1 or more)
}

fn one() -> u32 {
    1
}

fn on() -> bool {
    true
}

fn all_pools() -> Vec<Pool> {
    Pool::ALL.to_vec()
}

/// One background job's settings
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JobSet {
    pub model: Known,
    pub effort: Known,
    pub source: Result<Source, String>,
}

/// The runner's own defaults: a plan on Opus and a build on Sonnet, both by size, on the Sources table's order
impl Default for LaneSet {
    fn default() -> Self {
        let stage = |model: &str| Stage {
            model: Ok(model.into()),
            effort: Ok("by-size".into()),
        };
        LaneSet {
            plan: stage("opus"),
            build: stage("sonnet"),
            workflows: false,
            source: Ok(Source::Order),
            builders: 1,
        }
    }
}

/// The effort each item size takes, a Plan row and a Build row: S, M, L, XL; and the Review row: the model and effort of the
/// review after an M, L or XL build
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BySize {
    pub plan: BTreeMap<String, Known>,
    pub build: BTreeMap<String, Known>,
    #[serde(default)]
    pub review: BTreeMap<String, Stage>,
}

impl BySize {
    /// The row of a stage: "plan" is the Plan row, anything else the Build row
    pub fn row(&self, stage: &str) -> &BTreeMap<String, Known> {
        if stage == "plan" {
            &self.plan
        } else {
            &self.build
        }
    }
}

/// A row as the runner has it till set
fn defaults(row: &[(&str, &str)]) -> BTreeMap<String, Known> {
    row.iter()
        .map(|(size, effort)| ((*size).to_string(), Ok((*effort).to_string())))
        .collect()
}

impl Default for BySize {
    fn default() -> Self {
        BySize {
            plan: defaults(&BY_SIZE_PLAN),
            build: defaults(&BY_SIZE_BUILD),
            review: review_row(&Map::new()),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    /// By the settings key: "" (the features runner), bugs, testfix, tools, refactor
    pub lanes: BTreeMap<String, LaneSet>,
    /// By the job key: groom, docsweep, doctor, triage, finder
    #[serde(default)]
    pub jobs: BTreeMap<String, JobSet>,
    pub by_size: BySize,
    pub api_credit: bool,
    pub antigravity_on: bool,
    /// Whether the window restarts by itself on newer code (sessions.json autoUpdate); a missing key is on
    #[serde(default = "on")]
    pub auto_update: bool,
    /// When Antigravity's refusal wait ends (seconds since 1970); None for none
    pub antigravity_until: Result<Option<i64>, String>,
    /// When the API credit ran out (seconds since 1970); None for never
    pub used_up: Result<Option<i64>, String>,
    /// The Antigravity pools a session would start on now: switch on, no wait ahead, TOO_LOW % left or more (`Chain::can_run`, the
    /// session's own rule). Each Antigravity step of a chain is judged by its own pool
    #[serde(default = "all_pools")]
    pub pools_open: Vec<Pool>,
    pub models: Vec<ModelRow>,
    /// Antigravity's models and efforts, as last read from agy (state/agy-models.json), else the fallback list
    #[serde(default)]
    pub agy: AgyCatalog,
    /// The Plan and Build orders of the Sources table (state/sources.json), today's when it is missing or bad
    #[serde(default)]
    pub orders: Orders,
    /// Why that file was not read (the defaults then)
    #[serde(default)]
    pub orders_unread: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let empty = Map::new();
        Settings {
            lanes: LANES
                .iter()
                .map(|(key, _)| ((*key).to_string(), LaneSet::default()))
                .collect(),
            jobs: JOBS
                .iter()
                .map(|(key, ..)| ((*key).to_string(), job(&empty, key)))
                .collect(),
            by_size: BySize::default(),
            api_credit: false,
            antigravity_on: false,
            auto_update: true,
            antigravity_until: Ok(None),
            used_up: Ok(None),
            pools_open: all_pools(),
            models: vec![],
            agy: AgyCatalog::default(),
            orders: Orders::defaults(),
            orders_unread: None,
        }
    }
}

/// A /config name: no space, nothing a shell would read
pub(crate) fn model_ok(m: &str) -> bool {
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

fn stage(got: Option<&Value>, who: &str, model: &str) -> Stage {
    let one = record(got);
    Stage {
        model: known(&one, "model", &format!("{who} model"), model_ok, model)
            .map_err(|why| why.to_string()),
        effort: known(
            &one,
            "effort",
            &format!("{who} effort"),
            |e| EFFORTS.contains(&e),
            "by-size",
        )
        .map_err(|why| why.to_string()),
    }
}

fn source(got: &Map<String, Value>, id: &str) -> Result<Source, Error> {
    match field(got, "source") {
        Some(Value::String(s)) if s == "subscription" || s == "cloud" => Ok(Source::Subscription), // the cloud left the sources (2026-10-30)
        Some(Value::String(s)) if s == "api" => Ok(Source::Api),
        Some(Value::String(s)) if s == "antigravity" => Ok(Source::Antigravity),
        Some(v) => Err(Error::Unread(format!(
            "{FILE}: {id} source \"{}\" is not a source",
            shown(v)
        ))),
        None if field(got, "cloud") == Some(&Value::Bool(true)) => Ok(Source::Subscription), // cloud: true from before the sources
        None => Ok(Source::Order),
    }
}

pub(crate) fn lane(got: &Map<String, Value>, id: &str) -> LaneSet {
    let workflows = field(got, "workflows") == Some(&Value::Bool(true));
    let (plan, build) = if !got.contains_key("plan")
        && !got.contains_key("build")
        && (got.contains_key("model") || got.contains_key("effort"))
    {
        // from before the split: a plan on Opus and a build on its model ("default" is Sonnet), both by size
        let model = got.get("model").filter(|m| *m != "default");
        let mut one = Map::new();
        if let Some(m) = model {
            one.insert("model".into(), m.clone());
        }
        (
            stage(None, &format!("{id} plan"), "opus"),
            stage(Some(&Value::Object(one)), &format!("{id} build"), "sonnet"),
        )
    } else {
        (
            stage(got.get("plan"), &format!("{id} plan"), "opus"),
            stage(got.get("build"), &format!("{id} build"), "sonnet"),
        )
    };
    LaneSet {
        plan,
        build,
        workflows,
        source: source(got, id).map_err(|why| why.to_string()),
        builders: crate::control::builder::LaneBuilder::count(Some(&Value::Object(got.clone()))),
    }
}

/// One row of By size: each size of `got` checked, `defaults` where it is not there
fn row(
    got: &Map<String, Value>,
    stage: &str,
    defaults: &[(&str, &str)],
) -> BTreeMap<String, Known> {
    let one = |(size, default): &(&str, &str)| {
        let effort = known(
            got,
            size,
            &format!("by size {stage} {size}"),
            |e| SIZE_EFFORTS.contains(&e),
            default,
        )
        .map_err(|why| why.to_string());
        ((*size).to_string(), effort)
    };
    defaults.iter().map(one).collect()
}

/// The Review row: a model and an effort for M, L and XL, each checked (a Sonnet or a Haiku is not a model for a review)
fn review_row(got: &Map<String, Value>) -> BTreeMap<String, Stage> {
    let one = |(size, model, effort): &(&str, &str, &str)| {
        let cell = record(got.get(*size));
        let who = format!("by size review {size}");
        let stage = Stage {
            model: known(
                &cell,
                "model",
                &format!("{who} model"),
                |m| model_ok(m) && review_model(m),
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
        ((*size).to_string(), stage)
    };
    BY_SIZE_REVIEW.iter().map(one).collect()
}

/// What each item size takes, By size: sessions.json's top-level bySize, each cell checked. A bySize from before the
/// rows (sizes only) is the Plan row; the Build and Review rows then have their defaults
pub(crate) fn by_size(all: &Map<String, Value>) -> BySize {
    let got = record(all.get("bySize"));
    if !["plan", "build", "review"]
        .iter()
        .any(|key| got.contains_key(*key))
    {
        return BySize {
            plan: row(&got, "plan", &BY_SIZE_PLAN),
            build: row(&Map::new(), "build", &BY_SIZE_BUILD),
            review: review_row(&Map::new()),
        };
    }
    BySize {
        plan: row(&record(got.get("plan")), "plan", &BY_SIZE_PLAN),
        build: row(&record(got.get("build")), "build", &BY_SIZE_BUILD),
        review: review_row(&record(got.get("review"))),
    }
}

/// A background job's settings: its own key in `all`, falling back to Fable at high for the groom and the finder and to the Features runner's line
/// for the stage any other job borrows (with `by-size` read as M's cell of that stage's By size row)
pub(crate) fn job(all: &Map<String, Value>, key: &str) -> JobSet {
    const FABLE_HIGH: (&str, &str) = ("fable", "high");
    let app = lane(&record(all.get("app").or_else(|| all.get(""))), "app");
    let sizes = by_size(all);
    let stage_name = JOBS
        .iter()
        .find(|(k, ..)| *k == key)
        .map_or("plan", |(.., s)| *s);
    let part = if stage_name == "plan" {
        &app.plan
    } else {
        &app.build
    };
    let stage_model = part.model.as_deref().unwrap_or(if stage_name == "plan" {
        "opus"
    } else {
        "sonnet"
    });
    let m_effort = sizes
        .row(stage_name)
        .get("M")
        .and_then(|e| e.as_deref().ok())
        .unwrap_or(if stage_name == "plan" {
            "high"
        } else {
            "medium"
        });
    let stage_effort = match part.effort.as_deref() {
        Ok(e) if e != "by-size" => e,
        _ => m_effort,
    };
    let (default_model, default_effort) = if matches!(key, "groom" | "finder") {
        FABLE_HIGH
    } else {
        (stage_model, stage_effort)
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

/// sessions.json's lanes, jobs and sizes; a file that is no JSON, or no object, is an error in every model, effort and source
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
            build: stage,
            workflows: false,
            source: Err(why.clone()),
            builders: 1,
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
        let red = |row: &[(&str, &str)]| {
            row.iter()
                .map(|(size, _)| ((*size).to_string(), Err(why.clone())))
                .collect()
        };
        let review = BY_SIZE_REVIEW
            .iter()
            .map(|(size, ..)| {
                (
                    (*size).to_string(),
                    Stage {
                        model: Err(why.clone()),
                        effort: Err(why.clone()),
                    },
                )
            })
            .collect();
        (
            lanes,
            jobs,
            BySize {
                plan: red(&BY_SIZE_PLAN),
                build: red(&BY_SIZE_BUILD),
                review,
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

/// When Antigravity's refusal wait ends: Ok(None) when the file is missing, empty or 0
fn until(kept: &mut Kept, state: &Path) -> Result<Option<i64>, Error> {
    let Some(text) = kept.read(&state.join("antigravity-until")) else {
        return Ok(None);
    };
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<i64>() {
        Ok(0) => Ok(None),
        Ok(n) => Ok(Some(n)),
        Err(_) => Err(Error::Unread(format!(
            "state/antigravity-until: \"{text}\" is not a number of seconds"
        ))),
    }
}

/// When the API credit ran out (seconds since 1970); Ok(None) when it did not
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

/// The pools a session would start on now, by the files in `state` (`Pool::can_run`, the session's own rule)
fn pools_open(state: &Path) -> Vec<Pool> {
    let now = jiff::Timestamp::now();
    Pool::ALL
        .into_iter()
        .filter(|pool| pool.can_run(state, now))
        .collect()
}

/// Everything Settings shows, from the files in `state`; `sessions` holds the answers (for the model rows), `home`
/// Claude Code's config folder
pub fn read(kept: &mut Kept, state: &Path, sessions: &Path, home: &Path) -> Settings {
    let (lanes, jobs, by_size) = sessions_json(kept, state);
    let (orders, orders_unread) =
        Orders::of_text(kept.read(&state.join(super::sources::FILE)).as_deref());
    Settings {
        lanes,
        jobs,
        by_size,
        api_credit: kept.read(&state.join("api-key.on")).is_some(),
        antigravity_on: kept.read(&state.join("antigravity.on")).is_some(),
        auto_update: kept
            .json(&state.join("sessions.json"))
            .and_then(|j| j.get("autoUpdate")?.as_bool())
            .unwrap_or(true),
        antigravity_until: until(kept, state).map_err(|why| why.to_string()),
        used_up: used_up(kept, state).map_err(|why| why.to_string()),
        pools_open: pools_open(state),
        models: models::versions(kept, sessions, home),
        agy: agy::cached(kept.read(&state.join(agy::FILE)).as_deref()),
        orders,
        orders_unread,
    }
}

impl Settings {
    /// Every error in it, for the header's "N not read": the same words once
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
        }
        for j in self.jobs.values() {
            bad.extend(
                [&j.model, &j.effort]
                    .into_iter()
                    .filter_map(|k| k.as_ref().err()),
            );
            bad.extend(j.source.as_ref().err());
        }
        for row in [&self.by_size.plan, &self.by_size.build] {
            bad.extend(row.values().filter_map(|k| k.as_ref().err()));
        }
        for cell in self.by_size.review.values() {
            bad.extend(
                [&cell.model, &cell.effort]
                    .into_iter()
                    .filter_map(|k| k.as_ref().err()),
            );
        }
        bad.extend(self.antigravity_until.as_ref().err());
        bad.extend(self.used_up.as_ref().err());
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
