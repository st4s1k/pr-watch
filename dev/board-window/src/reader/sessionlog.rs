use super::buildcosts::{self, OLD_CUTOFF};
use super::estimate::Estimate;
use super::models;
use super::planstep;
use super::prices::Prices;
use super::sources::{Pool, Step, Way};
use super::transcripts::{self, agy_log_of, logs_of, read_agy_on, read_on, Place};
use super::Kept;
use crate::cmds::devhome::DevHome;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const KEPT: usize = 60;
const ENDED: i64 = 12 * 3600;
const PLAN_MINUTES: f64 = 10.0;

static STAMP: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)?-[^/]*$"));

pub struct SessionLog;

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

pub(super) struct MeasureDirs<'a> {
    pub answers: &'a Path,
    pub claude: &'a Path,
    pub brain: &'a Path,
}

pub(super) struct MeasuredCost {
    pub units: Option<f64>,
    pub pct: Option<f64>,
    pub usd: Option<f64>,
}

impl SessionLog {
    pub(super) fn beside(answer: &Path, ext: &str) -> PathBuf {
        PathBuf::from(format!("{}{ext}", answer.display()))
    }

    pub(super) fn brain_dir() -> PathBuf {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        crate::cmds::files::agy_brain_dir(&home)
    }

    pub(super) fn source_json(answer: &Path) -> Option<Value> {
        fs::read_to_string(Self::beside(answer, ".source"))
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
            let is_api = src.and_then(|j| j["step"].as_str().or_else(|| j["source"].as_str()))
                == Some("api");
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
        if Self::beside(answer, ".tokens").is_file() {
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
        Self::infer_source_with(
            name,
            answer,
            Self::source_json(answer).as_ref(),
            ready,
            saved_model,
        )
    }

    pub(super) fn infer_source_kept(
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
        let src = kept.json(&Self::beside(answer, ".source"));
        Self::infer_source_with(name, answer, src.as_ref(), ready, saved_model)
    }

    pub(super) fn infer_source_of(kept: &mut Kept, name: &str, answer: &Path) -> Step {
        Self::infer_source_kept(kept, name, answer, "", "", "")
    }

    pub(super) fn logged_source_of(kept: &mut Kept, name: &str, answer: &Path) -> Option<Step> {
        let src = kept.json(&Self::beside(answer, ".source"));
        if src.is_none() && !Self::beside(answer, ".tokens").is_file() {
            return None;
        }
        Some(Self::infer_source_with(name, answer, src.as_ref(), "", ""))
    }

    pub(super) fn last_line(text: &str) -> String {
        text.lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .unwrap_or("")
            .to_string()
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
        let began = Self::began_of(answer.file_name()?.to_str()?)?;
        let written = Timestamp::try_from(fs::metadata(answer).ok()?.modified().ok()?).ok()?;
        Some((began, written))
    }

    fn file_meta(path: &Path) -> Option<(i64, u64)> {
        let meta = fs::metadata(path).ok()?;
        let modified = Timestamp::try_from(meta.modified().ok()?).ok()?;
        Some((modified.as_second(), meta.len()))
    }

    fn session_ended(answer: &Path) -> Option<i64> {
        let txt = Self::file_meta(answer);
        if let Some((sec, _)) = txt.filter(|(_, len)| *len > 0) {
            return Some(sec);
        }
        if let Some((sec, _)) =
            Self::file_meta(&Self::beside(answer, ".err")).filter(|(_, len)| *len > 0)
        {
            return Some(sec);
        }
        txt.or_else(|| Self::file_meta(&Self::beside(answer, ".source")))
            .map(|(sec, _)| sec)
    }

    fn session_alive(answer: &Path) -> bool {
        fs::read_to_string(Self::beside(answer, ".pid"))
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
        if Self::is_txt(file) {
            Some(file)
        } else {
            file.strip_suffix(".source").filter(|b| Self::is_txt(b))
        }
    }

    fn collect_session_candidates(
        kept: &mut Kept,
        answers: &Path,
        window: TimeWindow,
    ) -> BTreeMap<String, i64> {
        let mut out = BTreeMap::new();
        let lower = window.start - ENDED * 2;
        let listed = kept.listed.names(answers);
        for file in listed.iter() {
            let Some(base) = Self::session_base(file) else {
                continue;
            };
            if base.get(..15).is_none_or(|s| s < OLD_CUTOFF) {
                continue;
            }
            let Some(began_sec) = Self::began_of(base).map(Timestamp::as_second) else {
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
        let ended = Self::session_ended(answer)?;
        if ended > window.start {
            Some(ended)
        } else {
            Self::session_alive(answer).then_some(window.end)
        }
    }

    pub(super) fn read_tokens(kept: &mut Kept, answer: &Path) -> f64 {
        kept.read(&Self::beside(answer, ".tokens"))
            .and_then(|t| t.trim().parse::<f64>().ok())
            .filter(|t| t.is_finite() && *t > 0.0)
            .unwrap_or(0.0)
    }

    pub(super) fn agy_session_units(kept: &mut Kept, answer: &Path, brain: &Path) -> f64 {
        let sid = Self::last_line(&kept.read(&Self::beside(answer, ".sid")).unwrap_or_default());
        if let Some(log) = agy_log_of(brain, &sid) {
            let mut place = Place::default();
            read_agy_on(&log, &mut place);
            if fs::metadata(&log).is_ok_and(|m| place.at == m.len()) {
                return place.units / 1e6;
            }
        }
        let tokens = Self::read_tokens(kept, answer);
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
        let brain = Self::brain_dir();
        let candidates = Self::collect_session_candidates(kept, answers, window);
        let mut out = Vec::new();
        for (name, began) in candidates {
            let answer = answers.join(&name);
            let Some(ended) = Self::bounded_ended(&answer, window) else {
                continue;
            };
            buildcosts::count_quota_span_read();
            if Self::infer_source_of(kept, &name, &answer) != source {
                continue;
            }
            let tokens = if matches!(source, Step::Agy(..)) {
                Self::agy_session_units(kept, &answer, &brain)
            } else {
                Self::read_tokens(kept, &answer)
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

    pub(super) fn took(answer: &Path) -> Option<f64> {
        let (began, written) = Self::span(answer)?;
        Some(Prices::round(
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
        ended.then(|| buildcosts::tagged(kept, tools, lane, title).0)
    }

    pub(super) fn plan_minutes(kept: &mut Kept, tools: &Path, size: &str) -> f64 {
        let home = DevHome::of(tools);
        let answers = home.join("sessions");
        let file = home.join("state").join(".board-plan-sizes.json");
        let mut sizes: BTreeMap<String, String> = buildcosts::stored(kept, &file);
        let names = planstep::items_in(kept, &answers);
        let names = &names[names.len().saturating_sub(KEPT)..];
        let before = sizes.len();
        sizes.retain(|n, _| names.contains(n));
        let mut changed = sizes.len() != before;
        let mut took_each = vec![];
        for name in names {
            let answer = answers.join(name.trim_end_matches(".item"));
            if !sizes.contains_key(name) {
                let Some(found) = Self::plan_size(kept, tools, &answers.join(name), &answer) else {
                    continue;
                };
                sizes.insert(name.clone(), found);
                changed = true;
            }
            if sizes.get(name).is_some_and(|s| s == size) {
                took_each.extend(Self::took(&answer));
            }
        }
        if changed {
            buildcosts::keep(&file, &sizes);
        }
        Estimate::middle(&took_each).map_or(PLAN_MINUTES, |m| Prices::round(m, 0))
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
        kept.read(&Self::beside(answer, ".usd"))?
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
                if let Some(usd) = Prices::usd_of_tokens(&t) {
                    total += usd;
                    found = true;
                }
            }
        }
        found.then(|| Prices::round(total, 4))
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
            if let Some(usd) = Prices::usd_of(model, t.input, t.cache_read, t.output) {
                total += usd;
                found = true;
            }
        }
        found.then(|| Prices::round(total, 4))
    }

    pub(super) fn session_cost(
        kept: &mut Kept,
        answer: &Path,
        claude: &Path,
        brain: &Path,
        source: Step,
        model: &str,
    ) -> Option<(f64, Option<f64>)> {
        let sid = Self::last_line(&kept.read(&Self::beside(answer, ".sid")).unwrap_or_default());
        if matches!(source, Step::Agy(..)) {
            if let Some(log) = agy_log_of(brain, &sid) {
                let mut place = Place::default();
                read_agy_on(&log, &mut place);
                if place.at != fs::metadata(&log).ok()?.len() {
                    return None;
                }
                let units = place.units / 1e6;
                let usd = source
                    .is_api()
                    .then(|| Self::agy_log_usd(&log, model))
                    .flatten();
                return Some((units, usd));
            }
            let tokens = kept
                .read(&Self::beside(answer, ".tokens"))?
                .trim()
                .parse::<f64>()
                .ok()?;
            let units = tokens * transcripts::AGY_WEIGHT / 1e6;
            let usd = source
                .is_api()
                .then(|| Prices::usd_of(model, tokens, 0.0, 0.0).map(|u| Prices::round(u, 4)))
                .flatten();
            return Some((units, usd));
        }
        let own = Self::logs(claude, &sid);
        if own.is_empty() {
            return None;
        }
        let units = Self::units_of(&own)?;
        let usd = if source == Step::Api {
            Self::read_usd(kept, answer).or_else(|| Self::claude_log_usd(&own))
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
            if Self::infer_source(name, &helper, "", "", "") != source {
                continue;
            }
            let helper_model = Self::source_json(&helper)
                .and_then(|j| j["model"].as_str().map(str::to_string))
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| model.to_string());
            let (u, d) = Self::session_cost(kept, &helper, claude, brain, source, &helper_model)?;
            total += u;
            if let Some(d) = d {
                total_usd = Some(total_usd.unwrap_or(0.0) + d);
            }
        }
        Some((total, total_usd))
    }

    pub(super) fn build_cost(
        kept: &mut Kept,
        answers: &Path,
        answer: &Path,
        claude: &Path,
        brain: &Path,
        source: Step,
        model: &str,
    ) -> Option<(f64, Option<f64>)> {
        let how_text = Self::how_of(kept, answer);
        let how: Vec<&str> = how_text.lines().collect();
        let (own_units, own_usd) = Self::session_cost(kept, answer, claude, brain, source, model)?;
        let (named_units, named_usd) =
            Self::named_cost(kept, answers, claude, brain, &how, source, model)?;
        let usd = match (own_usd, named_usd) {
            (Some(a), Some(b)) => Some(Prices::round(a + b, 4)),
            (Some(a), None) | (None, Some(a)) => Some(Prices::round(a, 4)),
            (None, None) => None,
        };
        Some((own_units + named_units, usd))
    }

    pub(super) fn ran_by(how: &str) -> (String, String) {
        let (model, effort) = models::ran(how);
        if models::ALIASES.contains(&model.as_str()) {
            (model, effort)
        } else {
            Default::default()
        }
    }

    pub(super) fn how_of(kept: &mut Kept, answer: &Path) -> String {
        kept.read(&PathBuf::from(format!("{}.how", answer.display())))
            .unwrap_or_default()
    }

    pub(super) fn model_and_effort(answer: &Path, how_text: &str) -> (String, String) {
        if let Some(j) = Self::source_json(answer) {
            let model = j["model"].as_str().unwrap_or("").trim();
            let effort = j["effort"].as_str().unwrap_or("").trim();
            if !model.is_empty() {
                return (model.to_string(), effort.to_string());
            }
        }
        Self::ran_by(how_text)
    }

    pub(super) fn infer_item_source(
        kept: &mut Kept,
        answers: &Path,
        sessions: &[String],
    ) -> Option<Step> {
        sessions
            .iter()
            .find_map(|name| Self::logged_source_of(kept, name, &answers.join(name)))
    }

    pub(super) fn measure_sessions(
        kept: &mut Kept,
        dirs: &MeasureDirs<'_>,
        sessions: &[String],
        source: Step,
        unit: Option<f64>,
    ) -> MeasuredCost {
        let mut seen = HashSet::new();
        let mut all_units = Vec::new();
        let mut total_usd = 0.0;
        let mut has_usd = false;
        let mut missing = false;
        for name in sessions {
            let answer = dirs.answers.join(name);
            if Self::infer_source_of(kept, name, &answer) != source {
                continue;
            }
            let sid = Self::last_line(
                &kept
                    .read(&dirs.answers.join(format!("{name}.sid")))
                    .unwrap_or_default(),
            );
            if sid.is_empty() || !seen.insert(sid) {
                continue;
            }
            let model = kept
                .read(&dirs.answers.join(format!("{name}.source")))
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|j| j["model"].as_str().map(str::to_string))
                .unwrap_or_default();
            match Self::session_cost(kept, &answer, dirs.claude, dirs.brain, source, &model) {
                Some((u, d)) => {
                    all_units.push(u);
                    if let Some(d) = d {
                        total_usd += d;
                        has_usd = true;
                    }
                }
                None => missing = true,
            }
        }
        let units =
            (!missing && !all_units.is_empty()).then(|| Prices::round(all_units.iter().sum(), 2));
        let pct = units.zip(unit).map(|(r, u)| Prices::window_pct(r, u));
        let usd = (source.is_api() && !missing && has_usd).then(|| Prices::round(total_usd, 4));
        MeasuredCost { units, pct, usd }
    }
}
