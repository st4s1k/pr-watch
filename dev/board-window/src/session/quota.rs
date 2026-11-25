// A pool's quota, as the devboard's last read of `agy /usage` says it (state/.progress-quota.json).
use super::pool::Pool;
use crate::reader::quota::{parse, Span};
use jiff::Timestamp;
use serde_json::Value;

/// A pool's limit with the least left: its %, "the week" or "the five hours", and its refill (seconds since 1970)
#[derive(Clone, Debug, PartialEq)]
pub struct Quota {
    pub percent: u8,
    pub of: String,
    pub until: i64,
}

impl Quota {
    /// The last quota read (state/.progress-quota.json, the devboard's `agy /usage`): the pool's limit with the least left; none
    /// when the read is older than 15 minutes, has no line for the pool or only "disabled" ones (the 429 refusal still catches those)
    pub fn of(json: &str, pool: Pool, now: Timestamp) -> Option<Quota> {
        let read: Value = serde_json::from_str(json).ok()?;
        let at = read["at"].as_f64()?;
        if now.as_millisecond() as f64 / 1000.0 - at > 15.0 * 60.0 {
            return None;
        }
        let mut low: Option<Quota> = None;
        for limit in parse(read["out"].as_str().unwrap_or(""))
            .into_iter()
            .flatten()
        {
            let (Some(percent), Some(until)) = (limit.left, limit.refill) else {
                continue;
            };
            if limit.family != pool.family() || low.as_ref().is_some_and(|l| percent >= l.percent) {
                continue;
            }
            let of = if limit.span == Span::FiveHours {
                "the five hours"
            } else {
                "the week"
            };
            low = Some(Quota {
                percent,
                of: of.to_string(),
                until,
            });
        }
        low
    }
}
