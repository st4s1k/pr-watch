use chrono::DateTime;
use prw_core::cli::usagebucket::UsageBucket;
use prw_core::cli::usagegroup::UsageGroup;
use prw_core::cli::Cli;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

pub use crate::agyanswer::{AgyAnswer, AgyUsage, RealAgyUsage};
use crate::lane::{DirectDb, UsageLane};
use crate::share::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceId {
    Claude,
    AgyClaude,
    AgyGemini,
}

impl SourceId {
    pub const ALL: [SourceId; 3] = [SourceId::Claude, SourceId::AgyClaude, SourceId::AgyGemini];

    pub fn key(self) -> &'static str {
        match self {
            SourceId::Claude => "claude",
            SourceId::AgyClaude => "agy-claude",
            SourceId::AgyGemini => "agy-gemini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SourceId::Claude => "Claude subscription",
            SourceId::AgyClaude => "Antigravity Claude",
            SourceId::AgyGemini => "Antigravity Gemini",
        }
    }

    pub fn note_key(self) -> &'static str {
        self.key()
    }

    pub fn held_key(self) -> &'static str {
        match self {
            SourceId::Claude => "week",
            SourceId::AgyClaude => "agy-claude",
            SourceId::AgyGemini => "agy-gemini",
        }
    }

    pub fn of_agy_group(name: &str) -> Option<SourceId> {
        let low = name.to_ascii_lowercase();
        if low.contains("claude") || low.contains("gpt") {
            Some(SourceId::AgyClaude)
        } else if low.contains("gemini") {
            Some(SourceId::AgyGemini)
        } else {
            None
        }
    }

    pub fn of_model(cli: Cli, model: &str) -> SourceId {
        let key = cli.provider().usage_pool(model);
        Self::ALL
            .into_iter()
            .find(|source| source.key() == key)
            .unwrap_or(SourceId::Claude)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgyPoolReading {
    pub source: SourceId,
    pub week: f64,
    pub week_reset: i64,
    pub window: Option<f64>,
    pub window_reset: Option<i64>,
    pub at: i64,
}

fn bucket_span(bucket: &UsageBucket) -> Option<Span> {
    let text = format!("{} {}", bucket.window, bucket.name).to_ascii_lowercase();
    if text.contains("week") || text.contains("7d") || text.contains("7 d") {
        Some(Span::Week)
    } else if text.contains("5h")
        || text.contains("5 h")
        || text.contains("5-hour")
        || text.contains("five")
        || text.contains("hour")
    {
        Some(Span::Window)
    } else {
        None
    }
}

fn reset_ts(text: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(text.trim())
        .ok()
        .map(|dt| dt.timestamp())
}

impl AgyPoolReading {
    pub fn from_groups(groups: &[UsageGroup], now: i64) -> Vec<AgyPoolReading> {
        let mut out = Vec::new();
        for group in groups {
            let Some(source) = SourceId::of_agy_group(&group.name) else {
                continue;
            };
            let week_bucket = group
                .buckets
                .iter()
                .find(|b| bucket_span(b) == Some(Span::Week));
            let window_bucket = group
                .buckets
                .iter()
                .find(|b| bucket_span(b) == Some(Span::Window));
            let Some(week_b) = week_bucket.or_else(|| {
                (group.buckets.len() == 1)
                    .then(|| group.buckets.first())
                    .flatten()
                    .filter(|b| bucket_span(b).is_none())
            }) else {
                continue;
            };
            let week_reset = reset_ts(&week_b.reset_time)
                .filter(|at| *at > now)
                .unwrap_or(now + Span::Week.length());
            let (window, window_reset) = match window_bucket {
                Some(b) => (Some(b.used_percent()), reset_ts(&b.reset_time)),
                None => (None, None),
            };
            let reading = AgyPoolReading {
                source,
                week: week_b.used_percent(),
                week_reset,
                window,
                window_reset,
                at: now,
            };
            if !out.iter().any(|one: &AgyPoolReading| one.source == source) {
                out.push(reading);
            }
        }
        out
    }

    pub fn cached(
        conn: &mut Db,
        state_dir: &StateDir,
        agy: &dyn AgyUsage,
        now: i64,
    ) -> Result<Vec<AgyPoolReading>, Failure> {
        Self::cached_in(&DirectDb::on(conn), state_dir, agy, now)
    }

    pub fn cached_in(
        lane: &impl UsageLane,
        state_dir: &StateDir,
        agy: &dyn AgyUsage,
        now: i64,
    ) -> Result<Vec<AgyPoolReading>, Failure> {
        let answer = AgyAnswer::last_in(lane, state_dir, agy, now)?;
        Ok(Self::from_groups(&answer.groups, answer.at))
    }
}
