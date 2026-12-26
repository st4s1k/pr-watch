use super::sources::Pool;
use super::{kept, transcripts, Kept};
use crate::cmds::devhome::DevHome;
use crate::cmds::usage::falls::Falls;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_store::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

const BEFORE_SECS: i64 = 12 * 3600;
const GRID_STEP: i64 = 900;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Fall {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub before: f64,
    #[serde(default)]
    pub after: f64,
    #[serde(default)]
    pub estimate: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct WeekSeries {
    pub points: Vec<[f64; 2]>,
    pub opens: f64,
    pub days: Vec<String>,
    pub start: String,
    pub builds: Vec<[f64; 2]>,
    pub prwatch: Vec<[f64; 2]>,
    #[serde(default)]
    pub extra: Vec<[f64; 2]>,
    #[serde(default)]
    pub extra_cap: Option<f64>,
    #[serde(default)]
    pub falls: Vec<Fall>,
}

fn path(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse(text: &str) -> Result<WeekSeries, Error> {
    let s: Value = serde_json::from_str(text)
        .map_err(|e| Error::Unread(format!("state/.progress-series is not JSON: {e}")))?;
    let points = path(&s["points"]);
    if !s["points"].is_array() || points.is_empty() {
        return Err(Error::Unread("state/.progress-series: no points".into()));
    }
    let opens = s["opens"]
        .as_f64()
        .ok_or_else(|| Error::Unread("state/.progress-series: opens is not a number".into()))?;
    let days: Vec<String> = s["days"]
        .as_array()
        .map(|d| {
            d.iter()
                .map(|x| x.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default();
    if days.len() != 7 {
        return Err(Error::Unread(format!(
            "state/.progress-series: {} day names, not 7",
            days.len()
        )));
    }
    Ok(WeekSeries {
        points,
        opens,
        days,
        start: s["start"].as_str().unwrap_or("").to_string(),
        builds: path(&s["builds"]),
        prwatch: path(&s["prwatch"]),
        extra: path(&s["extra"]),
        extra_cap: s["extra_cap"].as_f64(),
        falls: serde_json::from_value(s["falls"].clone()).unwrap_or_default(),
    })
}

pub fn read(kept: &mut Kept, tools: &Path) -> Result<Option<WeekSeries>, Error> {
    let file = DevHome::of(tools).join("state/.progress-series");
    kept.there(&file, "state/.progress-series")?
        .map(|text| parse(&text))
        .transpose()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    Builds,
    PrWatch,
    Sessions,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AgyRow {
    pub at: i64,
    pub units: f64,
    pub pool: Pool,
    pub caller: Caller,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct AgySplit {
    pub points: Vec<[f64; 2]>,
    pub builds: Vec<[f64; 2]>,
    pub prwatch: Vec<[f64; 2]>,
    #[serde(default)]
    pub falls: Vec<Fall>,
}

#[derive(Default)]
pub struct AgyCallers {
    pub builds: HashSet<String>,
    pub prwatch: HashSet<String>,
}

#[derive(Clone, Copy)]
pub struct AgyWindow {
    pub pool: Pool,
    pub start: i64,
    pub end: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub(crate) struct CachedLog {
    pub(crate) stamp: String,
    pub(crate) replies: Vec<(i64, f64, Pool)>,
}

#[derive(Clone, Copy)]
struct QuotaSpan {
    from: i64,
    to: i64,
    from_u: f64,
    to_u: f64,
}

#[derive(Clone, Copy)]
enum QuotaStep {
    Span(QuotaSpan),
    Fall { at: i64, before: f64, after: f64 },
}

pub(crate) fn agy_cache(kept: &mut Kept, file: &Path) -> Arc<BTreeMap<String, CachedLog>> {
    let mark = kept::mark(file);
    if let Some((was, cached)) = kept.agy_cache.get(file) {
        if *was == mark {
            return Arc::clone(cached);
        }
    }
    let parsed: Arc<BTreeMap<String, CachedLog>> = match mark.and_then(|_| {
        kept.reads += 1;
        fs::read_to_string(file).ok()
    }) {
        Some(text) => {
            kept.parsed += 1;
            Arc::new(serde_json::from_str(&text).unwrap_or_default())
        }
        None => Arc::default(),
    };
    kept.agy_cache
        .insert(file.to_path_buf(), (mark, Arc::clone(&parsed)));
    parsed
}

fn prw_callers(kept: &mut Kept, prw_db: &Path) -> Arc<[String]> {
    let mark = kept::db_mark(prw_db);
    if let Some((was, ids)) = kept.prw_callers.get(prw_db) {
        if *was == mark {
            return Arc::clone(ids);
        }
    }
    if mark.db.is_none() || !prw_db.is_file() {
        let empty: Arc<[String]> = Arc::default();
        kept.prw_callers
            .insert(prw_db.to_path_buf(), (mark, Arc::clone(&empty)));
        return empty;
    }
    kept.reads += 1;
    let Ok(db) = Store::open_read(prw_db) else {
        return Arc::default();
    };
    let Ok(rows) = db.rx().query_map(
        "SELECT claude FROM sessions WHERE claude != '' AND kind NOT IN ('mine', 'chat')",
        [],
        |row| row.get::<_, String>(0),
    ) else {
        return Arc::default();
    };
    let ids: Arc<[String]> = rows.into_iter().filter(|s| !s.is_empty()).collect();
    kept.prw_callers
        .insert(prw_db.to_path_buf(), (mark, Arc::clone(&ids)));
    ids
}

pub fn agy_callers(
    kept: &mut Kept,
    tools: &Path,
    prw_db: &Path,
    start: i64,
    tz: &TimeZone,
) -> AgyCallers {
    let from = Timestamp::from_second(start - BEFORE_SECS)
        .map(|t| t.to_zoned(tz.clone()).strftime("%Y%m%d-%H%M%S").to_string())
        .unwrap_or_default();
    let mut builds = HashSet::new();
    let sessions = DevHome::of(tools).join("sessions");
    let names = kept.listed.names(&sessions);
    for name in names.iter() {
        if !name.ends_with(".txt.sid") || name.starts_with('.') || *name < from {
            continue;
        }
        for line in kept
            .read(&sessions.join(name))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
        {
            builds.insert(line.to_string());
        }
    }
    let mut prwatch = HashSet::new();
    for sid in prw_callers(kept, prw_db).iter() {
        if !builds.contains(sid) {
            prwatch.insert(sid.clone());
        }
    }
    AgyCallers { builds, prwatch }
}

pub fn read_agy_rows(
    kept: &mut Kept,
    tools: &Path,
    brain: &Path,
    prw_db: &Path,
    window: AgyWindow,
    tz: &TimeZone,
) -> Vec<AgyRow> {
    let cache_file = DevHome::of(tools).join("usage/agy-usage-cache.json");
    let cached = agy_cache(kept, &cache_file);
    let mut updated: Option<BTreeMap<String, CachedLog>> = None;
    let callers = agy_callers(kept, tools, prw_db, window.start, tz);
    let mut rows = Vec::new();
    let logs = kept.listed.brain(brain, window.start);
    if brain.is_dir() {
        let mut seen = HashSet::new();
        for found in logs.iter() {
            let (sid, log) = (&found.sid, &found.log);
            if found.mtime < window.start {
                continue;
            }
            seen.insert(sid.clone());
            let stamp = found.stamp();
            let hit = updated
                .as_ref()
                .unwrap_or(&cached)
                .get(sid)
                .filter(|c| c.stamp == stamp);
            let parsed_fresh;
            let replies: &[(i64, f64, Pool)] = if let Some(entry) = hit {
                &entry.replies
            } else {
                let Ok(text) = fs::read_to_string(log) else {
                    continue;
                };
                parsed_fresh = transcripts::agy_model_replies(&text);
                updated.get_or_insert_with(|| (*cached).clone()).insert(
                    sid.clone(),
                    CachedLog {
                        stamp,
                        replies: parsed_fresh.clone(),
                    },
                );
                &parsed_fresh
            };
            let caller = if callers.builds.contains(sid) {
                Caller::Builds
            } else if callers.prwatch.contains(sid) {
                Caller::PrWatch
            } else {
                Caller::Sessions
            };
            for &(at, units, pool) in replies {
                if pool == window.pool && at >= window.start && at <= window.end {
                    rows.push(AgyRow {
                        at,
                        units,
                        pool,
                        caller,
                    });
                }
            }
        }
        let has_stale = updated
            .as_ref()
            .unwrap_or(&cached)
            .keys()
            .any(|sid| !seen.contains(sid));
        if has_stale {
            updated
                .get_or_insert_with(|| (*cached).clone())
                .retain(|sid, _| seen.contains(sid));
        }
    }
    if let Some(next) = updated {
        if let Some(parent) = cache_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string(&next) {
            if kept::save(&cache_file, &text) {
                let mark = kept::mark(&cache_file);
                kept.agy_cache.insert(cache_file, (mark, Arc::new(next)));
            }
        }
    }
    rows
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn push_split_point(out: &mut AgySplit, x: f64, all: f64, builds: f64, prwatch: f64) {
    let (all_r, builds_r, prwatch_r) = (round2(all), round2(builds), round2(prwatch));
    if out
        .points
        .last()
        .is_some_and(|p| (p[0] - x).abs() < 1e-9 && (p[1] - all_r).abs() < 1e-9)
    {
        return;
    }
    out.points.push([x, all_r]);
    out.builds.push([x, builds_r]);
    out.prwatch.push([x, prwatch_r]);
}

fn quota_spans(quota: &[(i64, f64)], start: i64) -> Vec<QuotaStep> {
    let mut steps = Vec::new();
    let (mut anchor_t, mut anchor_u) = if quota[0].0 > start {
        (start, 0.0)
    } else {
        quota[0]
    };
    for &(t, u) in quota {
        if t <= anchor_t {
            continue;
        }
        if u > anchor_u {
            steps.push(QuotaStep::Span(QuotaSpan {
                from: anchor_t,
                to: t,
                from_u: anchor_u,
                to_u: u,
            }));
            anchor_t = t;
            anchor_u = u;
        } else if Falls::fell(anchor_u, u) {
            steps.push(QuotaStep::Span(QuotaSpan {
                from: anchor_t,
                to: t,
                from_u: anchor_u,
                to_u: anchor_u,
            }));
            steps.push(QuotaStep::Fall {
                at: t,
                before: anchor_u,
                after: u,
            });
            anchor_t = t;
            anchor_u = u;
        }
    }
    if let Some(&(last_t, _)) = quota.last() {
        if last_t > anchor_t {
            steps.push(QuotaStep::Span(QuotaSpan {
                from: anchor_t,
                to: last_t,
                from_u: anchor_u,
                to_u: anchor_u,
            }));
        }
    }
    steps
}

struct SplitState<'a> {
    out: &'a mut AgySplit,
    start: i64,
    week: f64,
    level_builds: f64,
    level_prwatch: f64,
}

impl SplitState<'_> {
    fn x_of(&self, t: i64) -> f64 {
        ((t - self.start).to_f64().unwrap_or(0.0) / self.week * 100.0).clamp(0.0, 100.0)
    }

    fn push_fall(&mut self, at: i64, before: f64, after: f64) {
        let keep = if before > 0.0 { after / before } else { 0.0 };
        self.level_builds *= keep;
        self.level_prwatch *= keep;
        let x = self.x_of(at);
        self.out.falls.push(Fall {
            x,
            before,
            after,
            estimate: false,
        });
        push_split_point(self.out, x, after, self.level_builds, self.level_prwatch);
    }

    fn push_span(&mut self, span: QuotaSpan, sorted_rows: &[AgyRow], include_start: bool) {
        let delta = span.to_u - span.from_u;
        let in_span: Vec<&AgyRow> = sorted_rows
            .iter()
            .filter(|r| {
                if include_start {
                    r.at >= span.from && r.at <= span.to
                } else {
                    r.at > span.from && r.at <= span.to
                }
            })
            .collect();
        let total_u: f64 = in_span.iter().map(|r| r.units).sum();
        let builds_u: f64 = in_span
            .iter()
            .filter(|r| r.caller == Caller::Builds)
            .map(|r| r.units)
            .sum();
        let prwatch_u: f64 = in_span
            .iter()
            .filter(|r| r.caller == Caller::PrWatch)
            .map(|r| r.units)
            .sum();
        let mut at = span.from;
        let mut cursor = 0usize;
        let mut cum_all = 0.0_f64;
        let mut cum_builds = 0.0_f64;
        let mut cum_prwatch = 0.0_f64;
        let span_secs = (span.to - span.from).to_f64().unwrap_or(1.0);
        loop {
            while cursor < in_span.len() && in_span[cursor].at <= at {
                let r = in_span[cursor];
                cum_all += r.units;
                match r.caller {
                    Caller::Builds => cum_builds += r.units,
                    Caller::PrWatch => cum_prwatch += r.units,
                    Caller::Sessions => {}
                }
                cursor += 1;
            }
            let (y_all, y_builds, y_prwatch) = if total_u > 0.0 {
                (
                    span.from_u + delta * (cum_all / total_u),
                    self.level_builds + delta * (cum_builds / total_u),
                    self.level_prwatch + delta * (cum_prwatch / total_u),
                )
            } else {
                let frac = (at - span.from).to_f64().unwrap_or(0.0) / span_secs;
                (
                    span.from_u + delta * frac,
                    self.level_builds,
                    self.level_prwatch,
                )
            };
            let x = self.x_of(at);
            push_split_point(self.out, x, y_all, y_builds, y_prwatch);
            if at >= span.to {
                break;
            }
            at = (at + GRID_STEP).min(span.to);
        }
        if total_u > 0.0 {
            self.level_builds += delta * (builds_u / total_u);
            self.level_prwatch += delta * (prwatch_u / total_u);
        }
    }
}

pub fn agy_split(
    raw_quota: &[(i64, f64)],
    rows: &[AgyRow],
    start: i64,
    end: i64,
) -> Option<AgySplit> {
    if raw_quota.is_empty() || end <= start {
        return None;
    }
    let mut quota = raw_quota.to_vec();
    quota.sort_by_key(|(at, _)| *at);
    let mut sorted_rows = rows.to_vec();
    sorted_rows.sort_by_key(|r| r.at);
    let steps = quota_spans(&quota, start);
    if steps.is_empty() {
        return None;
    }
    let mut out = AgySplit::default();
    let mut state = SplitState {
        out: &mut out,
        start,
        week: (end - start).to_f64().unwrap_or(1.0),
        level_builds: 0.0,
        level_prwatch: 0.0,
    };
    let mut first_span = true;
    for step in steps {
        match step {
            QuotaStep::Fall { at, before, after } => state.push_fall(at, before, after),
            QuotaStep::Span(span) => {
                state.push_span(span, &sorted_rows, first_span);
                first_span = false;
            }
        }
    }
    (!out.points.is_empty()).then_some(out)
}
