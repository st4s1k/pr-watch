use super::building::Building;
use super::estimate::{CostUnit, Estimate};
use super::itemcosts::{self, Costs};
use super::items::{self, same_title, Item, Kind, Size};
use super::models;
use super::planstep;
use super::queue::QueueRow;
use super::sessions::Cost;
use super::settings::{BySizes, LaneSet, Settings};
use super::ship::ShipTimes;
use super::sources::{Pool, Step, Way};
use super::transcripts::{self, agy_log_of, logs_of, read_agy_on, read_on, Place};
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_core::cli::logtokens::LogTokens;
use regex::Regex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

thread_local! {
    static SPAN_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(crate) fn count_quota_span_read() {
    SPAN_READS.with(|c| c.set(c.get() + 1));
}

pub(crate) fn quota_span_reads() -> usize {
    SPAN_READS.with(std::cell::Cell::get)
}

pub const OLD_CUTOFF: &str = "20261204-141500";
pub(super) const QUOTA_VERSION: u8 = 2;
const KEPT: usize = 60;
const NEW: usize = 2;
const ENDED: i64 = 12 * 3600;
const LAST: usize = 10;
const PLAN_MINUTES: f64 = 10.0;
const PRICES: [(&str, f64); 10] = [
    ("fable", 40.0),
    ("opus", 20.0),
    ("sonnet", 10.0),
    ("haiku", 0.5),
    ("argon", 30.0),
    ("neon", 15.0),
    ("carbon", 15.0),
    ("orchestrator", 15.0),
    ("flash", 3.0),
    ("hydrogen", 3.0),
];

struct UsdPrice {
    alias: &'static str,
    input: f64,
    cache_read: f64,
    output: f64,
}

const USD_PRICES: [UsdPrice; 10] = [
    UsdPrice {
        alias: "fable",
        input: 10.0,
        cache_read: 1.0,
        output: 50.0,
    },
    UsdPrice {
        alias: "opus",
        input: 5.0,
        cache_read: 0.5,
        output: 25.0,
    },
    UsdPrice {
        alias: "sonnet",
        input: 3.0,
        cache_read: 0.3,
        output: 15.0,
    },
    UsdPrice {
        alias: "haiku",
        input: 1.0,
        cache_read: 0.1,
        output: 5.0,
    },
    UsdPrice {
        alias: "argon",
        input: 5.0,
        cache_read: 0.5,
        output: 30.0,
    },
    UsdPrice {
        alias: "neon",
        input: 2.5,
        cache_read: 0.25,
        output: 15.0,
    },
    UsdPrice {
        alias: "carbon",
        input: 2.5,
        cache_read: 0.25,
        output: 15.0,
    },
    UsdPrice {
        alias: "orchestrator",
        input: 2.5,
        cache_read: 0.25,
        output: 15.0,
    },
    UsdPrice {
        alias: "flash",
        input: 0.5,
        cache_read: 0.05,
        output: 3.0,
    },
    UsdPrice {
        alias: "hydrogen",
        input: 0.5,
        cache_read: 0.05,
        output: 3.0,
    },
];

static STAMP: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)?-[^/]*$"));

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Built {
    pub units: f64,
    pub size: String,
    pub kind: String,
    pub minutes: Option<f64>,
    pub lane: String,
    pub ready: String,
    pub sid: String,
    pub model: String,
    pub effort: String,
    pub source: Step,
    pub usd: Option<f64>,
    pub quota_pct: Option<f64>,
    pub live: PathBuf,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
struct Entry {
    units: Option<f64>,
    #[serde(default)]
    size: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    minutes: Option<f64>,
    #[serde(default)]
    lane: String,
    #[serde(default)]
    ready: String,
    #[serde(default)]
    sid: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    effort: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    usd: Option<f64>,
    #[serde(default)]
    quota_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quota_checked_at: Option<i64>,
    #[serde(default)]
    quota_version: u8,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

pub(super) struct SessionSpan {
    pub name: String,
    pub began: i64,
    pub ended: i64,
    pub tokens: f64,
}

impl SessionSpan {
    pub(super) fn weighted(&self) -> super::quota::WeightedSpan {
        super::quota::WeightedSpan {
            began: self.began,
            ended: self.ended,
            weight: self.tokens,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct TimeWindow {
    pub start: i64,
    pub end: i64,
}

impl TimeWindow {
    pub(super) fn from_bracket(b: super::quota::Bracket) -> Self {
        Self {
            start: b.before,
            end: b.after,
        }
    }

    pub(super) fn include(&mut self, other: Self) {
        self.start = self.start.min(other.start);
        self.end = self.end.max(other.end);
    }
}

pub fn usd_of(model: &str, input: f64, cache_read: f64, output: f64) -> Option<f64> {
    let lower = model.to_ascii_lowercase();
    let p = USD_PRICES.iter().find(|p| lower.contains(p.alias))?;
    Some((input * p.input + cache_read * p.cache_read + output * p.output) / 1e6)
}

pub fn usd_of_tokens(t: &LogTokens) -> Option<f64> {
    let written_1h = t.cache_creation_1h;
    let written_5m = (t.cache_creation - written_1h).max(0.0);
    let input = t.input + 1.25 * written_5m + 2.0 * written_1h;
    usd_of(&t.model, input, t.cache_read, t.output)
}

fn beside(answer: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}{ext}", answer.display()))
}

pub(super) fn brain_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    crate::cmds::files::agy_brain_dir(&home)
}

fn source_json(answer: &Path) -> Option<Value> {
    fs::read_to_string(beside(answer, ".source"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

fn infer_source_with(
    name: &str,
    answer: &Path,
    src: Option<&Value>,
    ready: &str,
    saved_model: &str,
) -> Step {
    let stamp = name.get(..15).unwrap_or(name);
    if stamp < OLD_CUTOFF {
        let is_api =
            src.and_then(|j| j["step"].as_str().or_else(|| j["source"].as_str())) == Some("api");
        return if is_api {
            Step::Api
        } else {
            Step::Subscription
        };
    }
    if let Some(j) = src {
        if let Some(step) = j["step"].as_str().and_then(Step::parse) {
            return step;
        }
        if j["source"].as_str() == Some("antigravity") {
            let model = j["model"]
                .as_str()
                .filter(|m| !m.is_empty())
                .unwrap_or(saved_model);
            return Step::Agy(
                Pool::of_model(model).unwrap_or(Pool::Gemini),
                Way::Subscription,
            );
        }
        if j["source"].as_str() == Some("claude") {
            return if j["step"].as_str() == Some("api") {
                Step::Api
            } else {
                Step::Subscription
            };
        }
    }
    if let Some(step) = ready.split_whitespace().find_map(Step::parse) {
        return step;
    }
    if ready.contains("Antigravity") {
        let pool = if ready.contains("Claude")
            || ready.contains("claude-")
            || saved_model.starts_with("claude-")
        {
            Pool::Claude
        } else {
            Pool::Gemini
        };
        let way = if ready.contains("API") || ready.contains("-api") {
            Way::Api
        } else {
            Way::Subscription
        };
        return Step::Agy(pool, way);
    }
    if beside(answer, ".tokens").is_file() {
        return Step::Agy(
            Pool::of_model(saved_model).unwrap_or(Pool::Gemini),
            Way::Subscription,
        );
    }
    Step::Subscription
}

pub fn infer_source(
    name: &str,
    answer: &Path,
    ready: &str,
    saved_source: &str,
    saved_model: &str,
) -> Step {
    if let Some(step) = Step::parse(saved_source) {
        return step;
    }
    infer_source_with(
        name,
        answer,
        source_json(answer).as_ref(),
        ready,
        saved_model,
    )
}

fn infer_source_kept(
    kept: &mut Kept,
    name: &str,
    answer: &Path,
    ready: &str,
    saved_source: &str,
    saved_model: &str,
) -> Step {
    if let Some(step) = Step::parse(saved_source) {
        return step;
    }
    let src = kept.json(&beside(answer, ".source"));
    infer_source_with(name, answer, src.as_ref(), ready, saved_model)
}

pub(super) fn infer_source_of(kept: &mut Kept, name: &str, answer: &Path) -> Step {
    infer_source_kept(kept, name, answer, "", "", "")
}

pub(super) fn logged_source_of(kept: &mut Kept, name: &str, answer: &Path) -> Option<Step> {
    let src = kept.json(&beside(answer, ".source"));
    if src.is_none() && !beside(answer, ".tokens").is_file() {
        return None;
    }
    Some(infer_source_with(name, answer, src.as_ref(), "", ""))
}

pub(super) fn last_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

pub(crate) fn round(x: f64, digits: i32) -> f64 {
    let p = 10f64.powi(digits);
    (x * p).round_ties_even() / p
}

pub(crate) fn window_pct(cost: f64, unit: f64) -> f64 {
    round(cost / unit, 1)
}

pub(super) fn began_of(name: &str) -> Option<Timestamp> {
    let c = STAMP.captures(name)?;
    let n = |i: usize| {
        c.get(i)
            .map_or(0, |m| m.as_str().parse::<i8>().unwrap_or(0))
    };
    let date = jiff::civil::Date::new(c[1].parse().ok()?, n(2), n(3)).ok()?;
    date.to_datetime(jiff::civil::Time::new(n(4), n(5), n(6), 0).ok()?)
        .to_zoned(TimeZone::system())
        .ok()
        .map(|z| z.timestamp())
}

pub(super) fn span(answer: &Path) -> Option<(Timestamp, Timestamp)> {
    let began = began_of(answer.file_name()?.to_str()?)?;
    let written = Timestamp::try_from(fs::metadata(answer).ok()?.modified().ok()?).ok()?;
    Some((began, written))
}

fn file_meta(path: &Path) -> Option<(i64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let modified = Timestamp::try_from(meta.modified().ok()?).ok()?;
    Some((modified.as_second(), meta.len()))
}

fn session_ended(answer: &Path) -> Option<i64> {
    let txt = file_meta(answer);
    if let Some((sec, _)) = txt.filter(|(_, len)| *len > 0) {
        return Some(sec);
    }
    if let Some((sec, _)) = file_meta(&beside(answer, ".err")).filter(|(_, len)| *len > 0) {
        return Some(sec);
    }
    txt.or_else(|| file_meta(&beside(answer, ".source")))
        .map(|(sec, _)| sec)
}

fn session_alive(answer: &Path) -> bool {
    fs::read_to_string(beside(answer, ".pid"))
        .ok()
        .and_then(|t| t.trim().parse::<i32>().ok())
        .is_some_and(|pid| pid > 0 && crate::cmds::files::alive(pid))
}

fn is_txt(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
}

fn session_base(file: &str) -> Option<&str> {
    if file.starts_with('.') {
        return None;
    }
    if is_txt(file) {
        Some(file)
    } else {
        file.strip_suffix(".source").filter(|b| is_txt(b))
    }
}

fn collect_session_candidates(answers: &Path, window: TimeWindow) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let lower = window.start - ENDED * 2;
    for entry in fs::read_dir(answers).into_iter().flatten().flatten() {
        let Ok(file) = entry.file_name().into_string() else {
            continue;
        };
        let Some(base) = session_base(&file) else {
            continue;
        };
        if base.get(..15).is_none_or(|s| s < OLD_CUTOFF) {
            continue;
        }
        let Some(began_sec) = began_of(base).map(Timestamp::as_second) else {
            continue;
        };
        if began_sec >= window.end || began_sec < lower {
            continue;
        }
        out.entry(base.to_string()).or_insert(began_sec);
    }
    out
}

fn bounded_ended(answer: &Path, window: TimeWindow) -> Option<i64> {
    let ended = session_ended(answer)?;
    if ended > window.start {
        Some(ended)
    } else {
        session_alive(answer).then_some(window.end)
    }
}

pub(super) fn read_tokens(kept: &mut Kept, answer: &Path) -> f64 {
    kept.read(&beside(answer, ".tokens"))
        .and_then(|t| t.trim().parse::<f64>().ok())
        .filter(|t| t.is_finite() && *t > 0.0)
        .unwrap_or(0.0)
}

pub(super) fn agy_session_units(kept: &mut Kept, answer: &Path, brain: &Path) -> f64 {
    let sid = last_line(&kept.read(&beside(answer, ".sid")).unwrap_or_default());
    if let Some(log) = agy_log_of(brain, &sid) {
        let mut place = Place::default();
        read_agy_on(&log, &mut place);
        if fs::metadata(&log).is_ok_and(|m| place.at == m.len()) {
            return place.units / 1e6;
        }
    }
    let tokens = read_tokens(kept, answer);
    if tokens > 0.0 {
        tokens * transcripts::AGY_WEIGHT / 1e6
    } else {
        0.0
    }
}

pub(super) fn history_window(history: &[super::quota::QuotaReading]) -> Option<TimeWindow> {
    let mut start = i64::MAX;
    let mut end = i64::MIN;
    for r in history.iter().filter(|r| !r.limits.is_empty()) {
        start = start.min(r.at);
        end = end.max(r.at);
    }
    (start <= end).then_some(TimeWindow { start, end })
}

pub(super) fn pool_spans_in(
    kept: &mut Kept,
    answers: &Path,
    source: Step,
    window: TimeWindow,
) -> Vec<SessionSpan> {
    if window.end < window.start {
        return Vec::new();
    }
    let brain = brain_dir();
    let candidates = collect_session_candidates(answers, window);
    let mut out = Vec::new();
    for (name, began) in candidates {
        let answer = answers.join(&name);
        let Some(ended) = bounded_ended(&answer, window) else {
            continue;
        };
        count_quota_span_read();
        if infer_source_of(kept, &name, &answer) != source {
            continue;
        }
        let tokens = if matches!(source, Step::Agy(..)) {
            agy_session_units(kept, &answer, &brain)
        } else {
            read_tokens(kept, &answer)
        };
        out.push(SessionSpan {
            name,
            began,
            ended,
            tokens,
        });
    }
    out
}

fn took(answer: &Path) -> Option<f64> {
    let (began, written) = span(answer)?;
    Some(round(
        (written.as_millisecond() - began.as_millisecond())
            .to_f64()
            .unwrap_or_default()
            / 60000.0,
        1,
    ))
}

fn plan_size(kept: &mut Kept, tools: &Path, named: &Path, answer: &Path) -> Option<String> {
    let said = kept.read(named).unwrap_or_default();
    let (lane, title) = planstep::lane_and_title(&said)?;
    let lane = if lane == "tests" { "testfix" } else { lane };
    let ended = !kept.read(answer).unwrap_or_default().trim().is_empty();
    ended.then(|| tagged(kept, tools, lane, title).0)
}

pub(super) fn plan_minutes(kept: &mut Kept, tools: &Path, size: &str) -> f64 {
    let home = DevHome::of(tools);
    let answers = home.join("sessions");
    let file = home.join("state").join(".board-plan-sizes.json");
    let mut sizes: BTreeMap<String, String> = stored(kept, &file);
    let names = planstep::items_in(&answers);
    let names = &names[names.len().saturating_sub(KEPT)..];
    let before = sizes.len();
    sizes.retain(|n, _| names.contains(n));
    let mut changed = sizes.len() != before;
    let mut took_each = vec![];
    for name in names {
        let answer = answers.join(name.trim_end_matches(".item"));
        if !sizes.contains_key(name) {
            let Some(found) = plan_size(kept, tools, &answers.join(name), &answer) else {
                continue;
            };
            sizes.insert(name.clone(), found);
            changed = true;
        }
        if sizes.get(name).is_some_and(|s| s == size) {
            took_each.extend(took(&answer));
        }
    }
    if changed {
        keep(&file, &sizes);
    }
    middle(&took_each).map_or(PLAN_MINUTES, |m| round(m, 0))
}

pub(super) fn logs(claude: &Path, sid: &str) -> Vec<PathBuf> {
    if sid.is_empty() {
        vec![]
    } else {
        logs_of(claude, sid, "")
    }
}

pub(super) fn units_of(logs: &[PathBuf]) -> Option<f64> {
    let mut raw = 0.0;
    for log in logs {
        let mut place = Place::default();
        read_on(log, &mut place);
        if place.at != fs::metadata(log).ok()?.len() {
            return None;
        }
        raw += place.units;
    }
    Some(raw / 1e6)
}

fn read_usd(kept: &mut Kept, answer: &Path) -> Option<f64> {
    kept.read(&beside(answer, ".usd"))?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|u| u.is_finite() && *u >= 0.0)
}

fn claude_log_usd(logs: &[PathBuf]) -> Option<f64> {
    let mut total = 0.0;
    let mut found = false;
    let mut seen = HashSet::new();
    for log in logs {
        let Ok(text) = fs::read_to_string(log) else {
            continue;
        };
        for entry in prw_core::cli::log::SessionLog::parse(prw_core::cli::Cli::Claude, &text) {
            let Some(t) = entry.tokens else {
                continue;
            };
            if !seen.insert(t.message_key.clone()) {
                continue;
            }
            if let Some(usd) = usd_of_tokens(&t) {
                total += usd;
                found = true;
            }
        }
    }
    found.then(|| round(total, 4))
}

fn agy_log_usd(log: &Path, fallback_model: &str) -> Option<f64> {
    let text = fs::read_to_string(log).ok()?;
    let mut total = 0.0;
    let mut found = false;
    let mut seen = HashSet::new();
    for entry in prw_core::cli::log::SessionLog::parse(prw_core::cli::Cli::Agy, &text) {
        if entry.who != prw_core::cli::logwho::LogWho::Model {
            continue;
        }
        let Some(t) = entry.tokens else {
            continue;
        };
        if !t.message_key.is_empty() && !seen.insert(t.message_key) {
            continue;
        }
        let model = if t.model.is_empty() {
            fallback_model
        } else {
            t.model.as_str()
        };
        if let Some(usd) = usd_of(model, t.input, t.cache_read, t.output) {
            total += usd;
            found = true;
        }
    }
    found.then(|| round(total, 4))
}

pub(super) fn session_cost(
    kept: &mut Kept,
    answer: &Path,
    claude: &Path,
    brain: &Path,
    source: Step,
    model: &str,
) -> Option<(f64, Option<f64>)> {
    let sid = last_line(&kept.read(&beside(answer, ".sid")).unwrap_or_default());
    if matches!(source, Step::Agy(..)) {
        if let Some(log) = agy_log_of(brain, &sid) {
            let mut place = Place::default();
            read_agy_on(&log, &mut place);
            if place.at != fs::metadata(&log).ok()?.len() {
                return None;
            }
            let units = place.units / 1e6;
            let usd = source.is_api().then(|| agy_log_usd(&log, model)).flatten();
            return Some((units, usd));
        }
        let tokens = kept
            .read(&beside(answer, ".tokens"))?
            .trim()
            .parse::<f64>()
            .ok()?;
        let units = tokens * transcripts::AGY_WEIGHT / 1e6;
        let usd = source
            .is_api()
            .then(|| usd_of(model, tokens, 0.0, 0.0).map(|u| round(u, 4)))
            .flatten();
        return Some((units, usd));
    }
    let own = logs(claude, &sid);
    if own.is_empty() {
        return None;
    }
    let units = units_of(&own)?;
    let usd = if source == Step::Api {
        read_usd(kept, answer).or_else(|| claude_log_usd(&own))
    } else {
        None
    };
    Some((units, usd))
}

fn named_cost(
    kept: &mut Kept,
    answers: &Path,
    claude: &Path,
    brain: &Path,
    how: &[&str],
    source: Step,
    model: &str,
) -> Option<(f64, Option<f64>)> {
    let names = [how.get(3), how.get(4)]
        .into_iter()
        .flatten()
        .flat_map(|l| l.split_whitespace());
    let ok = |n: &&str| {
        n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    let mut total = 0.0;
    let mut total_usd: Option<f64> = None;
    for name in names.filter(ok) {
        let helper = answers.join(name);
        if infer_source(name, &helper, "", "", "") != source {
            continue;
        }
        let helper_model = source_json(&helper)
            .and_then(|j| j["model"].as_str().map(str::to_string))
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| model.to_string());
        let (u, d) = session_cost(kept, &helper, claude, brain, source, &helper_model)?;
        total += u;
        if let Some(d) = d {
            total_usd = Some(total_usd.unwrap_or(0.0) + d);
        }
    }
    Some((total, total_usd))
}

fn build_cost(
    kept: &mut Kept,
    answers: &Path,
    answer: &Path,
    claude: &Path,
    brain: &Path,
    source: Step,
    model: &str,
) -> Option<(f64, Option<f64>)> {
    let how_text = how_of(kept, answer);
    let how: Vec<&str> = how_text.lines().collect();
    let (own_units, own_usd) = session_cost(kept, answer, claude, brain, source, model)?;
    let (named_units, named_usd) = named_cost(kept, answers, claude, brain, &how, source, model)?;
    let usd = match (own_usd, named_usd) {
        (Some(a), Some(b)) => Some(round(a + b, 4)),
        (Some(a), None) | (None, Some(a)) => Some(round(a, 4)),
        (None, None) => None,
    };
    Some((own_units + named_units, usd))
}

pub(super) fn item_of(kept: &mut Kept, tools: &Path, lane: &str, title: &str) -> Option<Item> {
    let folder = match lane {
        "bugs" => "bugs",
        "testfix" => "tests",
        "tools" => "tools",
        "refactor" => "refactor",
        _ => "app",
    };
    [folder.to_string(), format!("done/{folder}")]
        .into_iter()
        .find_map(|sub| {
            let found = items::fields_in(kept, &DevHome::of(tools).join("queue"), &sub);
            found
                .rows
                .into_iter()
                .find(|(i, _, _)| same_title(&i.title, title))
                .map(|(i, _, _)| i)
        })
}

fn tagged(kept: &mut Kept, tools: &Path, lane: &str, item: &str) -> (String, String) {
    item_of(kept, tools, lane, item).map_or_else(Default::default, |i| {
        (i.size.word().to_string(), i.kind.word().to_string())
    })
}

fn age(path: &Path, now: Timestamp) -> Option<i64> {
    let written = Timestamp::try_from(fs::metadata(path).ok()?.modified().ok()?).ok()?;
    Some(now.as_second() - written.as_second())
}

fn ran_by(how: &str) -> (String, String) {
    let (model, effort) = models::ran(how);
    if models::ALIASES.contains(&model.as_str()) {
        (model, effort)
    } else {
        Default::default()
    }
}

fn how_of(kept: &mut Kept, answer: &Path) -> String {
    kept.read(&PathBuf::from(format!("{}.how", answer.display())))
        .unwrap_or_default()
}

fn model_and_effort(answer: &Path, how_text: &str) -> (String, String) {
    if let Some(j) = source_json(answer) {
        let model = j["model"].as_str().unwrap_or("").trim();
        let effort = j["effort"].as_str().unwrap_or("").trim();
        if !model.is_empty() {
            return (model.to_string(), effort.to_string());
        }
    }
    ran_by(how_text)
}

fn read_build(
    kept: &mut Kept,
    tools: &Path,
    claude: &Path,
    answer: &Path,
    now: Timestamp,
) -> Option<Entry> {
    let said = kept.read(answer).unwrap_or_default();
    let result = said
        .lines()
        .rfind(|l| {
            ["READY ", "WAITING ", "FAILED ", "PARKED "]
                .iter()
                .any(|p| l.starts_with(p))
        })
        .unwrap_or("");
    let sid_file = beside(answer, ".sid");
    let Some(ready) = result.strip_prefix("READY ") else {
        let old = age(answer, now)
            .or_else(|| age(&sid_file, now))
            .is_none_or(|a| a > ENDED);
        return (!result.is_empty() || old).then(Entry::default);
    };
    let item = ready.split_once(' ').map_or("", |(_, rest)| rest);
    let sid = last_line(&kept.read(&sid_file).unwrap_or_default());
    let how_text = how_of(kept, answer);
    let how: Vec<&str> = how_text.lines().collect();
    let (model, effort) = model_and_effort(answer, &how_text);
    let name = answer.file_name().map_or("", |n| n.to_str().unwrap_or(""));
    let source = infer_source(name, answer, ready, "", &model);
    let brain = brain_dir();
    let answers = DevHome::of(tools).join("sessions");
    let Some((units, usd)) = build_cost(kept, &answers, answer, claude, &brain, source, &model)
    else {
        return Some(Entry::default());
    };
    let lane = lane_of(&how);
    let (size, kind) = tagged(kept, tools, lane, item);
    Some(Entry {
        units: Some(units),
        size,
        kind,
        minutes: took(answer),
        lane: lane.into(),
        ready: ready.into(),
        sid,
        model,
        effort,
        source: source.word().into(),
        usd,
        quota_pct: None,
        quota_checked_at: None,
        quota_version: QUOTA_VERSION,
        extra: BTreeMap::new(),
    })
}

struct PoolBuildBackfill {
    window: TimeWindow,
    items: Vec<SessionSpan>,
}

fn collect_build_brackets(
    kept: &mut Kept,
    answers: &Path,
    claude: &Path,
    names: &[String],
    history: &[super::quota::QuotaReading],
    max_hist: i64,
    store: &mut BTreeMap<String, Entry>,
) -> (BTreeMap<Pool, PoolBuildBackfill>, bool) {
    let mut by_pool: BTreeMap<Pool, PoolBuildBackfill> = BTreeMap::new();
    let mut changed = false;
    let brain = brain_dir();
    for name in names {
        let Some((pool, checked_at, upgrading, model)) = store
            .get(name)
            .filter(|e| {
                e.units.is_some()
                    && (e.quota_version < QUOTA_VERSION
                        || (e.quota_pct.is_none()
                            && e.quota_checked_at.is_none_or(|t| t < max_hist)))
            })
            .and_then(|e| {
                let source = infer_source_kept(
                    kept,
                    name,
                    &answers.join(name),
                    &e.ready,
                    &e.source,
                    &e.model,
                );
                match source {
                    Step::Agy(pool, Way::Subscription) => Some((
                        pool,
                        if e.quota_version < QUOTA_VERSION {
                            None
                        } else {
                            e.quota_checked_at
                        },
                        e.quota_version < QUOTA_VERSION,
                        e.model.clone(),
                    )),
                    _ => None,
                }
            })
        else {
            continue;
        };
        let answer = answers.join(name);
        if upgrading {
            let source = Step::Agy(pool, Way::Subscription);
            if let Some((units, _)) =
                build_cost(kept, answers, &answer, claude, &brain, source, &model)
            {
                if let Some(entry) = store.get_mut(name) {
                    entry.units = Some(units);
                    changed = true;
                }
            }
        }
        let bounds = span(&answer).and_then(|(began, ended)| {
            let (b, e) = (began.as_second(), ended.as_second());
            super::quota::bracket_bounds(history, b, e).map(|br| (b, e, br))
        });
        let Some((began, ended, br)) = bounds else {
            if let Some(entry) = store.get_mut(name) {
                entry.quota_checked_at = Some(max_hist);
                entry.quota_version = QUOTA_VERSION;
                changed = true;
            }
            continue;
        };
        if br.after <= checked_at.unwrap_or(i64::MIN) {
            if let Some(entry) = store.get_mut(name) {
                entry.quota_checked_at = Some(max_hist);
                entry.quota_version = QUOTA_VERSION;
                changed = true;
            }
            continue;
        }
        let tokens = read_tokens(kept, &answer);
        let tw = TimeWindow::from_bracket(br);
        let entry = by_pool.entry(pool).or_insert_with(|| PoolBuildBackfill {
            window: tw,
            items: Vec::new(),
        });
        entry.window.include(tw);
        entry.items.push(SessionSpan {
            name: name.clone(),
            began,
            ended,
            tokens,
        });
    }
    (by_pool, changed)
}

fn backfill_build_quota(
    kept: &mut Kept,
    state: &Path,
    answers: &Path,
    claude: &Path,
    names: &[String],
    store: &mut BTreeMap<String, Entry>,
) -> bool {
    let any_signin = names.iter().any(|name| {
        store
            .get(name)
            .filter(|e| {
                e.units.is_some() && (e.quota_pct.is_none() || e.quota_version < QUOTA_VERSION)
            })
            .is_some_and(|e| {
                infer_source_kept(
                    kept,
                    name,
                    &answers.join(name),
                    &e.ready,
                    &e.source,
                    &e.model,
                )
                .is_agy_signin()
            })
    });
    if !any_signin {
        return false;
    }
    let history = super::quota::read_history_kept(kept, state);
    let Some(max_hist) = history
        .iter()
        .filter(|r| !r.limits.is_empty())
        .map(|r| r.at)
        .max()
    else {
        return false;
    };
    let (by_pool, mut changed) =
        collect_build_brackets(kept, answers, claude, names, &history, max_hist, store);
    let hist_win = history_window(&history);
    for (pool, group) in by_pool {
        let mut win = group.window;
        if let Some(hw) = hist_win {
            win.include(hw);
        }
        let all = pool_spans_in(kept, answers, Step::Agy(pool, Way::Subscription), win);
        let all_weighted: Vec<super::quota::WeightedSpan> =
            all.iter().map(SessionSpan::weighted).collect();
        let unit = super::quota::pool_unit(&history, pool, &all_weighted);
        for cand in &group.items {
            let entry_units = store
                .get(&cand.name)
                .and_then(|e| e.units)
                .filter(|u| *u > 0.0);
            let pct = if let (Some(u), Some(pu)) = (entry_units, unit) {
                Some(round(u / pu, 2))
            } else {
                let own = cand.weighted();
                let mut spans: Vec<super::quota::WeightedSpan> = all
                    .iter()
                    .filter(|s| s.name != cand.name)
                    .map(SessionSpan::weighted)
                    .collect();
                spans.push(own);
                super::quota::share_pct(&history, pool, own, &spans).map(|p| round(p, 2))
            };
            if let Some(entry) = store.get_mut(&cand.name) {
                if let Some(p) = pct {
                    entry.quota_pct = Some(p);
                }
                entry.quota_checked_at = Some(max_hist);
                entry.quota_version = QUOTA_VERSION;
                changed = true;
            }
        }
    }
    changed
}

fn lane_of<'a>(how: &[&'a str]) -> &'a str {
    how.get(1).map_or("", |l| l.trim())
}

fn fill(kept: &mut Kept, answer: &Path, entry: &mut Entry) -> bool {
    let said = kept.read(answer).unwrap_or_default();
    let Some(ready) = said
        .lines()
        .rfind(|l| l.starts_with("READY "))
        .and_then(|l| l.strip_prefix("READY "))
    else {
        return false;
    };
    let how_text = how_of(kept, answer);
    entry.lane = lane_of(&how_text.lines().collect::<Vec<_>>()).to_string();
    entry.ready = ready.to_string();
    entry.sid = last_line(
        &kept
            .read(&PathBuf::from(format!("{}.sid", answer.display())))
            .unwrap_or_default(),
    );
    true
}

fn stored<T: DeserializeOwned>(kept: &mut Kept, file: &Path) -> BTreeMap<String, T> {
    kept.json(file)
        .and_then(|j| serde_json::from_value(j).ok())
        .unwrap_or_default()
}

fn keep<T: Serialize>(file: &Path, entries: &BTreeMap<String, T>) {
    super::kept::save(file, &serde_json::to_string(entries).unwrap_or_default());
}

pub fn read(kept: &mut Kept, tools: &Path, claude: &Path) -> Vec<Built> {
    read_at(kept, tools, claude, Timestamp::now())
}

pub fn read_at(kept: &mut Kept, tools: &Path, claude: &Path, now: Timestamp) -> Vec<Built> {
    let (state, answers) = (
        DevHome::of(tools).join("state"),
        DevHome::of(tools).join("sessions"),
    );
    let costs = state.join(".board-build-costs.json");
    let mut store: BTreeMap<String, Entry> = stored(kept, &costs);
    let mut names: Vec<String> = fs::read_dir(&answers)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.retain(|n| n.ends_with("-build.txt.sid") && !n.starts_with('.'));
    for n in &mut names {
        n.truncate(n.len() - ".sid".len());
    }
    names.sort();
    names.drain(..names.len().saturating_sub(KEPT));
    let mut changed = store.keys().any(|n| !names.contains(n));
    for name in &names {
        let Some(entry) = store.get_mut(name).filter(|e| {
            e.units.is_some()
                && (e.minutes.is_none()
                    || e.ready.is_empty()
                    || e.sid.is_empty()
                    || e.model.is_empty())
        }) else {
            continue;
        };
        if entry.minutes.is_none() {
            entry.minutes = took(&answers.join(name));
            changed |= entry.minutes.is_some();
        }
        if entry.ready.is_empty() || entry.sid.is_empty() {
            changed |= fill(kept, &answers.join(name), entry);
        }
        if entry.model.is_empty() {
            (entry.model, entry.effort) = ran_by(&how_of(kept, &answers.join(name)));
            changed |= !entry.model.is_empty();
        }
    }
    let mut read = 0;
    let fresh: Vec<&String> = names
        .iter()
        .rev()
        .filter(|n| !store.contains_key(*n))
        .collect();
    for name in fresh {
        if read >= NEW {
            break;
        }
        let Some(entry) = read_build(kept, tools, claude, &answers.join(name), now) else {
            continue;
        };
        read += usize::from(entry.units.is_some());
        store.insert(name.clone(), entry);
        changed = true;
    }
    if backfill_build_quota(kept, &state, &answers, claude, &names, &mut store) {
        changed = true;
    }
    if changed {
        store.retain(|n, _| names.contains(n));
        keep(&costs, &store);
    }
    let built = |name: &String, e: &Entry| {
        let source = infer_source(name, &answers.join(name), &e.ready, &e.source, &e.model);
        let live_path = beside(&answers.join(name), ".live");
        let live = if source.is_agy() && live_path.is_file() {
            live_path
        } else {
            PathBuf::new()
        };
        Some(Built {
            units: e.units?,
            size: e.size.clone(),
            kind: e.kind.clone(),
            minutes: e.minutes,
            lane: e.lane.clone(),
            ready: e.ready.clone(),
            sid: e.sid.clone(),
            model: e.model.clone(),
            effort: e.effort.clone(),
            source,
            usd: e.usd,
            quota_pct: e.quota_pct,
            live,
        })
    };
    names
        .iter()
        .filter_map(|n| store.get(n).and_then(|e| built(n, e)))
        .collect()
}

pub(super) fn like(of: (&str, &str), size: &str, kind: &str, level: usize) -> bool {
    match level {
        0 => !size.is_empty() && of.0 == size && of.1 == kind,
        1 => !size.is_empty() && of.0 == size,
        _ => true,
    }
}

pub(super) fn middle(xs: &[f64]) -> Option<f64> {
    let last = &xs[xs.len().saturating_sub(LAST)..];
    (!last.is_empty()).then(|| ShipTimes::median(last))
}

pub fn ratio(item: &str, other: &str) -> f64 {
    let price = |model: &str| {
        PRICES
            .iter()
            .find(|(alias, _)| model.contains(alias))
            .map(|(_, price)| *price)
    };
    price(item)
        .zip(price(other))
        .map_or(1.0, |(item, other)| item / other)
}

pub fn expected(
    builds: &[Built],
    source: Step,
    size: &str,
    kind: &str,
    by: (&str, &str),
) -> Option<f64> {
    let builds: Vec<&Built> = builds.iter().filter(|b| b.source == source).collect();
    if builds.is_empty() {
        return None;
    }
    let (model, effort) = by;
    let same = |b: &&Built| !model.is_empty() && b.model == model;
    let exact = |b: &&Built| same(b) && b.effort == effort;
    let units = |level, of: &dyn Fn(&&Built) -> bool| {
        let xs: Vec<f64> = builds
            .iter()
            .filter(|b| like((&b.size, &b.kind), size, kind, level) && of(b))
            .map(|b| b.units)
            .collect();
        middle(&xs)
    };
    let others = |level| {
        let xs: Vec<f64> = builds
            .iter()
            .filter(|b| like((&b.size, &b.kind), size, kind, level) && !same(b))
            .map(|b| b.units * ratio(model, &b.model))
            .collect();
        middle(&xs)
    };
    units(0, &exact)
        .or_else(|| units(1, &exact))
        .or_else(|| units(0, &same))
        .or_else(|| units(1, &same))
        .or_else(|| others(0))
        .or_else(|| others(1))
        .or_else(|| units(2, &same))
        .or_else(|| others(2))
        .map(|m| round(m, 2))
}

pub fn minutes_of(builds: &[Built], size: &str, kind: &str) -> Option<f64> {
    let timed = |level| {
        let xs: Vec<f64> = builds
            .iter()
            .filter(|b| like((&b.size, &b.kind), size, kind, level))
            .filter_map(|b| b.minutes)
            .collect();
        middle(&xs)
    };
    (0..2).find_map(timed).map(|m| round(m, 0))
}

pub struct PriceOn<'a> {
    pub built: &'a [Built],
    pub items: &'a Costs,
    pub usual: Option<f64>,
    pub unit: Option<f64>,
    pub building: Option<&'a Building>,
    pub settings: Option<&'a Settings>,
    pub lane_key: &'a str,
    pub now: Timestamp,
    pub log: &'a [String],
}

pub struct RowEstimate {
    pub cost: Option<f64>,
    pub window_pct: Option<f64>,
    pub estimate: Estimate,
}

pub fn estimate_for(
    on: &PriceOn,
    resolved: &super::settings::ResolvedBuild,
    size: &str,
    kind: &str,
) -> RowEstimate {
    let by = (resolved.model.as_str(), resolved.effort.as_str());
    match resolved.step {
        Step::Subscription => {
            let cloud_units = resolved
                .cloud
                .then(|| {
                    super::cloudcompare::Compare::estimate(on.log, &format!("{} · {}", by.0, by.1))
                })
                .flatten();
            let units = cloud_units
                .or_else(|| itemcosts::estimate(on.items, on.built, resolved.step, size, kind, by));
            let pct = units
                .zip(on.unit)
                .map(|(cost, unit)| window_pct(cost, unit));
            RowEstimate {
                cost: units,
                window_pct: pct,
                estimate: Estimate {
                    source: resolved.step,
                    unit: CostUnit::ClaudeWeekPct,
                    value: pct,
                    has_fallback: resolved.has_fallback,
                },
            }
        }
        s if s.is_api() => {
            let usd = itemcosts::estimate_usd(on.items, on.built, s, size, kind, by);
            RowEstimate {
                cost: None,
                window_pct: None,
                estimate: Estimate {
                    source: s,
                    unit: CostUnit::Dollars,
                    value: usd,
                    has_fallback: resolved.has_fallback,
                },
            }
        }
        _ => {
            let pct =
                itemcosts::estimate_quota_pct(on.items, on.built, resolved.step, size, kind, by);
            let estimate = if pct.is_some() {
                Estimate {
                    source: resolved.step,
                    unit: CostUnit::QuotaPct,
                    value: pct,
                    has_fallback: resolved.has_fallback,
                }
            } else {
                let tokens = itemcosts::estimate(on.items, on.built, resolved.step, size, kind, by);
                Estimate {
                    source: resolved.step,
                    unit: CostUnit::Tokens,
                    value: tokens,
                    has_fallback: resolved.has_fallback,
                }
            };
            RowEstimate {
                cost: None,
                window_pct: None,
                estimate,
            }
        }
    }
}

fn set_time_and_building(row: &mut QueueRow, on: &PriceOn) {
    let size = row.size.map_or("", Size::word);
    let kind = row.kind.as_ref().map_or("", Kind::word);
    row.minutes = minutes_of(on.built, size, kind)
        .or(on.usual)
        .filter(|m| *m != 0.0);
    if let (true, Some(b)) = (row.building, on.building) {
        row.spent = match b.cost {
            Ok(Cost::Units(u)) => Some(u),
            _ => None,
        };
        row.ran = Some(b.ran);
    }
}

pub fn price_on(rows: &mut [QueueRow], on: &PriceOn) {
    for row in rows.iter_mut() {
        let (size, kind) = (
            row.size.map_or("", Size::word),
            row.kind.as_ref().map_or("", Kind::word),
        );
        if let Some(s) = on.settings {
            match s.build_step(on.lane_key, row.size, on.now) {
                Ok(resolved) => {
                    let priced = estimate_for(on, &resolved, size, kind);
                    row.source = Some(resolved.step);
                    row.model = Some(resolved.model);
                    row.effort = Some(resolved.effort);
                    row.cost = priced.cost;
                    row.window_pct = priced.window_pct;
                    row.estimate = Some(priced.estimate);
                    row.unknown_why = None;
                }
                Err(why) => {
                    row.source = None;
                    row.model = None;
                    row.effort = None;
                    row.cost = None;
                    row.window_pct = None;
                    row.estimate = None;
                    row.unknown_why = Some(why.to_string());
                }
            }
        } else {
            row.source = None;
            row.model = None;
            row.effort = None;
            row.estimate = None;
            row.unknown_why = Some(if row.size.is_none() {
                "No size on this item.".to_string()
            } else {
                "Settings were not read.".to_string()
            });
            if row.size.is_some() {
                let by = LaneSet::default().resolved(
                    &BySizes::default(),
                    Step::Subscription.word(),
                    "build",
                    size,
                );
                let units = itemcosts::estimate(
                    on.items,
                    on.built,
                    Step::Subscription,
                    size,
                    kind,
                    (&by.0, &by.1),
                );
                row.cost = units;
                row.window_pct = units
                    .zip(on.unit)
                    .map(|(cost, unit)| window_pct(cost, unit));
            } else {
                row.cost = None;
                row.window_pct = None;
            }
        }
        set_time_and_building(row, on);
    }
}

pub fn price(
    rows: &mut [QueueRow],
    built: &[Built],
    items: &Costs,
    usual: Option<f64>,
    unit: Option<f64>,
    building: Option<&Building>,
    set: (&LaneSet, &BySizes),
) {
    let on = PriceOn {
        built,
        items,
        usual,
        unit,
        building,
        settings: None,
        lane_key: "",
        now: Timestamp::now(),
        log: &[],
    };
    for row in rows.iter_mut() {
        let (size, kind) = (
            row.size.map_or("", Size::word),
            row.kind.as_ref().map_or("", Kind::word),
        );
        let by = set
            .0
            .resolved(set.1, Step::Subscription.word(), "build", size);
        let units = itemcosts::estimate(
            on.items,
            on.built,
            Step::Subscription,
            size,
            kind,
            (&by.0, &by.1),
        );
        row.cost = units;
        row.window_pct = units
            .zip(on.unit)
            .map(|(cost, unit)| window_pct(cost, unit));
        row.estimate = row.window_pct.map(|pct| Estimate {
            source: Step::Subscription,
            unit: CostUnit::ClaudeWeekPct,
            value: Some(pct),
            has_fallback: false,
        });
        set_time_and_building(row, &on);
    }
}
