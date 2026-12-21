use super::sources::Pool;
use super::Kept;
use crate::cmds::files::{put_unique, with_lock};
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub const FILE: &str = ".progress-quota.json";
pub const HISTORY_FILE: &str = "agy-quota-reads.json";
const FILE_LOCK: &str = ".progress-quota.lock";
const HISTORY_LOCK: &str = ".agy-quota-reads.lock";
const KEEP_HISTORY_SECS: i64 = 8 * 24 * 3600;
pub const BRACKET_BEFORE_SECS: i64 = 2 * 3600;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    FiveHours,
    Week,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Limit {
    pub family: String,
    pub span: Span,
    pub left: Option<f64>,
    #[serde(default)]
    pub refill: String,
}

impl Limit {
    pub fn matches_pool(&self, pool: Pool) -> bool {
        let lower = self.family.to_ascii_lowercase();
        match pool {
            Pool::Claude => lower.contains("claude"),
            Pool::Gemini => lower.contains("gemini"),
        }
    }

    pub fn is_exhausted(&self) -> bool {
        self.left.is_some_and(|n| n <= 0.0)
    }

    pub fn used(&self) -> Option<f64> {
        self.left.map(|n| (100.0 - n).clamp(0.0, 100.0))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Quota {
    pub at: i64,
    pub limits: Vec<Limit>,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct QuotaReading {
    pub at: i64,
    pub limits: Vec<Limit>,
}

fn parse_span(text: &str) -> Option<Span> {
    let lower = text.trim().to_ascii_lowercase();
    if lower.contains("week") || lower.contains("7d") || lower.contains("7 d") {
        Some(Span::Week)
    } else if lower.contains("5h")
        || lower.contains("5 h")
        || lower.contains("5-hour")
        || lower.contains("five")
        || lower.contains("hour")
    {
        Some(Span::FiveHours)
    } else {
        None
    }
}

enum Left {
    Pct(f64),
    Off,
}

fn parse_left(text: &str) -> Option<Left> {
    let lower = text.trim().to_ascii_lowercase();
    if lower == "disabled" || lower == "off" || lower == "none" {
        return Some(Left::Off);
    }
    let bare = lower
        .trim_end_matches("left")
        .trim()
        .trim_end_matches('%')
        .trim();
    let num: f64 = bare.parse().ok()?;
    if !num.is_finite() || !(0.0..=100.0).contains(&num) {
        return None;
    }
    Some(Left::Pct(num))
}

pub fn parse(text: &str) -> Vec<Limit> {
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 3 {
            continue;
        }
        let family = parts[0].trim();
        if family.is_empty() {
            continue;
        }
        let Some(span) = parse_span(parts[1]) else {
            continue;
        };
        let Some(parsed) = parse_left(parts[2]) else {
            continue;
        };
        let left = match parsed {
            Left::Pct(n) => Some(n),
            Left::Off => None,
        };
        let refill = parts.get(3).map_or("", |s| s.trim()).to_string();
        out.push(Limit {
            family: family.to_string(),
            span,
            left,
            refill,
        });
    }
    out
}

pub fn read(kept: &mut Kept, state: &Path) -> Option<Quota> {
    kept.json(&state.join(FILE))
        .and_then(|v| serde_json::from_value(v).ok())
}

pub fn read_file(state: &Path) -> Option<Quota> {
    fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

pub fn write_file(state: &Path, quota: &Quota) {
    let text = serde_json::to_string_pretty(quota).unwrap_or_default() + "\n";
    let _ = with_lock(&state.join(FILE_LOCK), || {
        let _ = put_unique(&state.join(FILE), &text);
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bracket {
    pub before: i64,
    pub after: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeightedSpan {
    pub began: i64,
    pub ended: i64,
    pub weight: f64,
}

pub fn read_history(state: &Path) -> Vec<QuotaReading> {
    fs::read_to_string(state.join(HISTORY_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn read_history_kept(kept: &mut Kept, state: &Path) -> Arc<[QuotaReading]> {
    let path = state.join(HISTORY_FILE);
    let mark = super::kept::mark(&path);
    if let Some((was_at, was, history)) = &kept.history {
        if *was_at == path && *was == mark {
            return Arc::clone(history);
        }
    }
    kept.reads += 1;
    let text = mark.and_then(|_| fs::read_to_string(&path).ok());
    if text.is_some() {
        kept.parsed += 1;
    }
    let history: Arc<[QuotaReading]> = text
        .and_then(|t| serde_json::from_str::<Vec<QuotaReading>>(&t).ok())
        .unwrap_or_default()
        .into();
    kept.history = Some((path, mark, Arc::clone(&history)));
    history
}

fn bracket_readings(
    history: &[QuotaReading],
    began: i64,
    ended: i64,
) -> Option<(&QuotaReading, &QuotaReading)> {
    if ended < began {
        return None;
    }
    let before = history
        .iter()
        .filter(|r| !r.limits.is_empty() && r.at <= began && began - r.at <= BRACKET_BEFORE_SECS)
        .max_by_key(|r| r.at)?;
    let after = history
        .iter()
        .filter(|r| !r.limits.is_empty() && r.at >= ended)
        .min_by_key(|r| r.at)?;
    Some((before, after))
}

pub fn bracket_bounds(history: &[QuotaReading], began: i64, ended: i64) -> Option<Bracket> {
    let (before, after) = bracket_readings(history, began, ended)?;
    Some(Bracket {
        before: before.at,
        after: after.at,
    })
}

pub fn append_history(state: &Path, reading: QuotaReading) {
    let _ = with_lock(&state.join(HISTORY_LOCK), || {
        let path = state.join(HISTORY_FILE);
        let mut all = match fs::read_to_string(&path) {
            Ok(text) if text.trim().is_empty() => Vec::new(),
            Ok(text) => match serde_json::from_str::<Vec<QuotaReading>>(&text) {
                Ok(list) => list,
                Err(_) => return,
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(_) => return,
        };
        let oldest = reading.at - KEEP_HISTORY_SECS;
        all.push(reading);
        all.retain(|r| r.at >= oldest);
        let text = serde_json::to_string(&all).unwrap_or_default() + "\n";
        let _ = put_unique(&path, &text);
    });
}

fn pool_drop(before: &QuotaReading, after: &QuotaReading, pool: Pool) -> Option<f64> {
    for span in [Span::Week, Span::FiveHours] {
        let b_lim = before
            .limits
            .iter()
            .find(|l| l.matches_pool(pool) && l.span == span);
        let a_lim = after
            .limits
            .iter()
            .find(|l| l.matches_pool(pool) && l.span == span);
        let (Some(b), Some(a)) = (b_lim, a_lim) else {
            continue;
        };
        let (Some(bl), Some(al)) = (b.left, a.left) else {
            continue;
        };
        if b.refill != a.refill || bl < al {
            continue;
        }
        return Some(bl - al);
    }
    None
}

fn span_weight(span: WeightedSpan, before: i64, after: i64, use_weight: bool) -> f64 {
    let overlap = (span.ended.min(after) - span.began.max(before))
        .max(1)
        .to_f64()
        .unwrap_or(1.0);
    if use_weight {
        let duration = (span.ended - span.began).max(1).to_f64().unwrap_or(1.0);
        span.weight * overlap / duration
    } else {
        overlap
    }
}

pub fn share_pct(
    history: &[QuotaReading],
    pool: Pool,
    own: WeightedSpan,
    all: &[WeightedSpan],
) -> Option<f64> {
    let (before, after) = bracket_readings(history, own.began, own.ended)?;
    let drop = pool_drop(before, after, pool)?;
    let overlapping: Vec<WeightedSpan> = all
        .iter()
        .copied()
        .filter(|s| s.began < after.at && s.ended > before.at)
        .collect();
    if overlapping.is_empty() {
        return Some(drop);
    }
    let use_weight = own.weight > 0.0 && overlapping.iter().all(|s| s.weight > 0.0);
    let own_w = span_weight(own, before.at, after.at, use_weight);
    let total_w: f64 = overlapping
        .iter()
        .map(|s| span_weight(*s, before.at, after.at, use_weight))
        .sum();
    if total_w <= 0.0 {
        return Some(drop);
    }
    Some(drop * (own_w / total_w).min(1.0))
}

struct PoolPoint<'a> {
    at: i64,
    left: f64,
    refill: &'a str,
}

fn epoch_unit(points: &[PoolPoint<'_>], spans: &[WeightedSpan]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let mut total_drop = 0.0;
    let mut total_units = 0.0;
    let mut start = 0;
    while start < points.len() {
        let mut end = start;
        while end + 1 < points.len() {
            let prev = &points[end];
            let next = &points[end + 1];
            let reset = prev.refill != next.refill
                || (next.refill.is_empty() && next.left > prev.left + 5.0)
                || next.left > prev.left + 10.0;
            if reset {
                break;
            }
            end += 1;
        }
        let first = &points[start];
        let last = &points[end];
        if last.at > first.at && first.left > last.left {
            let drop = first.left - last.left;
            let overlapping: Vec<&WeightedSpan> = spans
                .iter()
                .filter(|s| s.began < last.at && s.ended > first.at)
                .collect();
            if !overlapping.is_empty() && overlapping.iter().all(|s| s.weight > 0.0) {
                let units: f64 = overlapping
                    .iter()
                    .map(|s| span_weight(**s, first.at, last.at, true))
                    .sum();
                if units > 0.0 {
                    total_drop += drop;
                    total_units += units;
                }
            }
        }
        start = end + 1;
    }
    (total_drop > 0.0 && total_units > 0.0).then(|| total_units / total_drop)
}

pub fn pool_unit(history: &[QuotaReading], pool: Pool, spans: &[WeightedSpan]) -> Option<f64> {
    for span in [Span::Week, Span::FiveHours] {
        let mut points: Vec<PoolPoint<'_>> = history
            .iter()
            .filter_map(|r| {
                let lim = r
                    .limits
                    .iter()
                    .find(|l| l.matches_pool(pool) && l.span == span)?;
                let left = lim.left?;
                Some(PoolPoint {
                    at: r.at,
                    left,
                    refill: lim.refill.as_str(),
                })
            })
            .collect();
        points.sort_by_key(|p| p.at);
        if let Some(unit) = epoch_unit(&points, spans) {
            return Some(unit);
        }
    }
    None
}

pub fn bracket_pct(
    history: &[QuotaReading],
    pool: Pool,
    began: i64,
    ended: i64,
    others: &[(i64, i64)],
) -> Option<f64> {
    let own = WeightedSpan {
        began,
        ended,
        weight: 0.0,
    };
    let mut all = Vec::with_capacity(others.len() + 1);
    all.push(own);
    for &(ob, oe) in others {
        all.push(WeightedSpan {
            began: ob,
            ended: oe,
            weight: 0.0,
        });
    }
    share_pct(history, pool, own, &all)
}
