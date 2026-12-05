use super::sources::Pool;
use super::Kept;
use crate::cmds::files::{put_unique, with_lock};
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const FILE: &str = ".progress-quota.json";
pub const HISTORY_FILE: &str = "agy-quota-reads.json";
const FILE_LOCK: &str = ".progress-quota.lock";
const HISTORY_LOCK: &str = ".agy-quota-reads.lock";
pub const MAX_HISTORY: usize = 200;
pub const BRACKET_BEFORE_SECS: i64 = 15 * 60;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    FiveHours,
    Week,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub family: String,
    pub span: Span,
    pub left: Option<u8>,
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
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Quota {
    pub at: i64,
    pub limits: Vec<Limit>,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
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
    Pct(u8),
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
    let pct = num.round().to_u8()?;
    Some(Left::Pct(pct))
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

pub fn read_history(state: &Path) -> Vec<QuotaReading> {
    fs::read_to_string(state.join(HISTORY_FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn read_history_kept(kept: &mut Kept, state: &Path) -> Vec<QuotaReading> {
    kept.json(&state.join(HISTORY_FILE))
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn bracket_bounds(history: &[QuotaReading], began: i64, ended: i64) -> Option<Bracket> {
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
        all.push(reading);
        let drop = all.len().saturating_sub(MAX_HISTORY);
        all.drain(..drop);
        let text = serde_json::to_string(&all).unwrap_or_default() + "\n";
        let _ = put_unique(&path, &text);
    });
}

pub fn bracket_pct(
    history: &[QuotaReading],
    pool: Pool,
    began: i64,
    ended: i64,
    others: &[(i64, i64)],
) -> Option<f64> {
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
    if others
        .iter()
        .any(|(ob, oe)| *ob < after.at && *oe > before.at)
    {
        return None;
    }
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
        return Some(f64::from(bl - al));
    }
    None
}
