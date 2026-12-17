use super::defaults::{
    agy_claude_effort, agy_claude_model, field, is_gemini, known, model_ok, shown, Known, Stage,
    BY_SIZE, EFFORTS, FILE, JOBS, JOB_EFFORTS, JOB_SETTINGS, LANES, LANE_DEFAULTS,
};
use super::json::{by_size, BySizes};
use crate::cmds::files::object;
use crate::reader::agy::{self, AgyCatalog};
use crate::reader::gateheld::GateHeld;
use crate::reader::holds::iso;
use crate::reader::items::Size;
use crate::reader::models::{self, ModelRow};
use crate::reader::quota::Quota;
use crate::reader::sources::{Orders, Pool, Step};
use crate::reader::{record, Kept};
use crate::session::chain::{Chain, ChainSources};
use crate::session::masters::{self, Masters};
use crate::session::pool::KeyRest;
use crate::session::sourcepick::{OnGate, SourcePick, SourceState};
use crate::session::Settings as SessionSettings;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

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
    pub quota: Option<Quota>,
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
                .filter(|(_, held)| GateHeld::lasts(held, &now))
                .filter_map(|(word, held)| {
                    let step = Step::parse(word)?;
                    let goes_on = held
                        .get("goes_on")
                        .and_then(Value::as_str)
                        .and_then(iso)
                        .map(jiff::Timestamp::as_second);
                    Some(HeldPool { step, goes_on })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn read(kept: &mut Kept, state: &Path, sessions: &Path, home: &Path) -> Settings {
    let (lanes, jobs, by_size) = sessions_json(kept, state);
    let (orders, orders_unread) = Orders::of_text(
        kept.read(&state.join(crate::reader::sources::FILE))
            .as_deref(),
    );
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
        quota: crate::reader::quota::read(kept, state),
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
        size: Option<Size>,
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

    pub fn source_state<'a>(
        &'a self,
        steps: &'a [Step],
        pick: Source,
        job_waits: bool,
        now: jiff::Timestamp,
    ) -> SourceState<'a> {
        let key_rests = Step::ALL.map(|step| {
            if step.is_agy() {
                self.rest_of(step).ahead(now.as_second())
            } else {
                None
            }
        });
        SourceState {
            steps,
            pick,
            pinned: self.orders.pinned,
            masters: self.on,
            key_rests,
            quota: self.quota.as_ref(),
            credit_used_up_at: self.used_up.as_ref().ok().copied().flatten(),
            week_full: self.held.week_full,
            job_waits,
            gate_held: &self.held.pools,
            on_gate: OnGate::of(self.orders.gate_fallback),
            urgent: false,
            now,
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
        let steps = self.chain_of(pick, stage, base, cells);
        SourcePick::new(self.source_state(&steps, pick, false, now))
            .display_step(self.fallback_step(pick))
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
        let key = if lane_key == "queue" { "" } else { lane_key };
        let job_waits = key != "doctor" && JOBS.iter().any(|(k, ..)| *k == key);
        let pick = self.lane_pick(lane_key);
        let steps = self.lane_chain(lane_key, stage, size);
        SourcePick::new(self.source_state(&steps, pick, job_waits, now))
            .display_step(self.fallback_step(pick))
    }

    pub fn first_step_open(
        &self,
        lane_key: &str,
        stage: &str,
        size: &str,
        now: jiff::Timestamp,
    ) -> (Step, bool) {
        let pick = self.lane_pick(lane_key);
        let steps = self.lane_chain(lane_key, stage, size);
        let picked = SourcePick::new(self.source_state(&steps, pick, false, now))
            .first_ready()
            .unwrap_or_else(|| self.fallback_step(pick));
        let has_fallback = steps
            .iter()
            .skip_while(|s| **s != picked)
            .skip(1)
            .any(|s| *s != picked);
        (picked, has_fallback)
    }

    pub fn ready_steps(
        &self,
        lane_key: &str,
        stage: &str,
        size: &str,
        now: jiff::Timestamp,
    ) -> Vec<Step> {
        let pick = self.lane_pick(lane_key);
        let steps = self.lane_chain(lane_key, stage, size);
        SourcePick::new(self.source_state(&steps, pick, false, now)).ready_steps()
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
