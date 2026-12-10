use super::sources::Pool;
use super::{kept, transcripts, Kept};
use crate::cmds::devhome::DevHome;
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
use std::time::UNIX_EPOCH;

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
    match kept.read(&file) {
        Some(text) => parse(&text).map(Some),
        None if file.exists() => Err(Error::Unread(
            "state/.progress-series cannot be read".into(),
        )),
        None => Ok(None),
    }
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
struct CachedLog {
    stamp: String,
    replies: Vec<(i64, f64, Pool)>,
}

#[derive(Clone, Copy)]
struct QuotaSpan {
    from: i64,
    to: i64,
    from_u: f64,
    to_u: f64,
}

pub fn agy_callers(tools: &Path, prw_db: &Path, start: i64, tz: &TimeZone) -> AgyCallers {
    let from = Timestamp::from_second(start - BEFORE_SECS)
        .map(|t| t.to_zoned(tz.clone()).strftime("%Y%m%d-%H%M%S").to_string())
        .unwrap_or_default();
    let mut builds = HashSet::new();
    for entry in fs::read_dir(DevHome::of(tools).join("sessions"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".txt.sid") || name.starts_with('.') || name < from {
            continue;
        }
        for line in fs::read_to_string(entry.path())
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
        {
            builds.insert(line.to_string());
        }
    }
    let mut prwatch = HashSet::new();
    if prw_db.is_file() {
        if let Ok(db) = Store::open_read(prw_db) {
            if let Ok(ids) = db.rx().query_map(
                "SELECT claude FROM sessions WHERE claude != '' AND kind NOT IN ('mine', 'chat')",
                [],
                |row| row.get::<_, String>(0),
            ) {
                for sid in ids {
                    if !sid.is_empty() && !builds.contains(&sid) {
                        prwatch.insert(sid);
                    }
                }
            }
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
    let mut cache: BTreeMap<String, CachedLog> = kept
        .read(&cache_file)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut changed = false;
    let callers = agy_callers(tools, prw_db, window.start, tz);
    let mut rows = Vec::new();
    if let Ok(entries) = fs::read_dir(brain) {
        let mut seen = HashSet::new();
        for entry in entries.flatten() {
            let sid = entry.file_name().to_string_lossy().to_string();
            let Some(log) = transcripts::agy_log_of(brain, &sid) else {
                continue;
            };
            let Ok(meta) = fs::metadata(&log) else {
                continue;
            };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .and_then(|d| i64::try_from(d.as_secs()).ok())
                .unwrap_or(0);
            if mtime < window.start {
                continue;
            }
            seen.insert(sid.clone());
            let stamp = format!("{}:{mtime}", meta.len());
            let replies = if let Some(hit) = cache.get(&sid).filter(|c| c.stamp == stamp) {
                hit.replies.clone()
            } else {
                let Ok(text) = fs::read_to_string(&log) else {
                    continue;
                };
                let parsed = transcripts::agy_model_replies(&text);
                cache.insert(
                    sid.clone(),
                    CachedLog {
                        stamp,
                        replies: parsed.clone(),
                    },
                );
                changed = true;
                parsed
            };
            let caller = if callers.builds.contains(&sid) {
                Caller::Builds
            } else if callers.prwatch.contains(&sid) {
                Caller::PrWatch
            } else {
                Caller::Sessions
            };
            for (at, units, pool) in replies {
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
        let before = cache.len();
        cache.retain(|sid, _| seen.contains(sid));
        if cache.len() != before {
            changed = true;
        }
    }
    if changed {
        if let Some(parent) = cache_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string(&cache) {
            let _ = kept::save(&cache_file, &text);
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

fn quota_spans(quota: &[(i64, f64)], start: i64) -> Vec<QuotaSpan> {
    let mut spans = Vec::new();
    let (mut anchor_t, mut anchor_u) = if quota[0].0 > start {
        (start, 0.0)
    } else {
        quota[0]
    };
    let mut prev_t = anchor_t;
    for &(t, u) in quota {
        if t <= anchor_t {
            continue;
        }
        if u > anchor_u {
            spans.push(QuotaSpan {
                from: anchor_t,
                to: t,
                from_u: anchor_u,
                to_u: u,
            });
            anchor_t = t;
            anchor_u = u;
        } else if u < anchor_u - 1.0 {
            if prev_t > anchor_t {
                spans.push(QuotaSpan {
                    from: anchor_t,
                    to: prev_t,
                    from_u: anchor_u,
                    to_u: anchor_u,
                });
            }
            spans.push(QuotaSpan {
                from: prev_t,
                to: t,
                from_u: anchor_u,
                to_u: u,
            });
            anchor_t = t;
            anchor_u = u;
        }
        prev_t = t;
    }
    if let Some(&(last_t, _)) = quota.last() {
        if last_t > anchor_t {
            spans.push(QuotaSpan {
                from: anchor_t,
                to: last_t,
                from_u: anchor_u,
                to_u: anchor_u,
            });
        }
    }
    spans
}

pub fn agy_split(
    raw_quota: &[(i64, f64)],
    rows: &[AgyRow],
    start: i64,
    end: i64,
) -> Option<AgySplit> {
    if raw_quota.is_empty() || rows.is_empty() || end <= start {
        return None;
    }
    let mut quota = raw_quota.to_vec();
    quota.sort_by_key(|(at, _)| *at);
    let mut sorted_rows = rows.to_vec();
    sorted_rows.sort_by_key(|r| r.at);
    let spans = quota_spans(&quota, start);
    if spans.is_empty() {
        return None;
    }
    let week = (end - start).to_f64().unwrap_or(1.0);
    let x_of = |t: i64| ((t - start).to_f64().unwrap_or(0.0) / week * 100.0).clamp(0.0, 100.0);
    let mut out = AgySplit::default();
    let mut level_builds = 0.0_f64;
    let mut level_prwatch = 0.0_f64;
    for (idx, span) in spans.iter().enumerate() {
        let delta = span.to_u - span.from_u;
        if delta < 0.0 {
            let keep = if span.from_u > 0.0 {
                (span.to_u / span.from_u).clamp(0.0, 1.0)
            } else {
                0.0
            };
            push_split_point(
                &mut out,
                x_of(span.from),
                span.from_u,
                level_builds,
                level_prwatch,
            );
            level_builds *= keep;
            level_prwatch *= keep;
            push_split_point(
                &mut out,
                x_of(span.to),
                span.to_u,
                level_builds,
                level_prwatch,
            );
            continue;
        }
        let in_span: Vec<&AgyRow> = sorted_rows
            .iter()
            .filter(|r| {
                if idx == 0 {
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
                    level_builds + delta * (cum_builds / total_u),
                    level_prwatch + delta * (cum_prwatch / total_u),
                )
            } else {
                let frac = (at - span.from).to_f64().unwrap_or(0.0) / span_secs;
                (span.from_u + delta * frac, level_builds, level_prwatch)
            };
            push_split_point(&mut out, x_of(at), y_all, y_builds, y_prwatch);
            if at >= span.to {
                break;
            }
            at = (at + GRID_STEP).min(span.to);
        }
        if total_u > 0.0 {
            level_builds += delta * (builds_u / total_u);
            level_prwatch += delta * (prwatch_u / total_u);
        }
    }
    (!out.points.is_empty()).then_some(out)
}
