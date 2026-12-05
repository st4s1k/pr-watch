use crate::reader::quota::Quota;
use crate::reader::sources::{Pool, Step, Way};
use jiff::Timestamp;

const DEFAULT_REST: i64 = 3600;

pub struct PoolQuota;

impl PoolQuota {
    pub fn has_pool(quota: &Quota, pool: Pool) -> bool {
        quota
            .limits
            .iter()
            .any(|l| l.matches_pool(pool) && l.left.is_some())
    }

    pub fn exhausted(quota: &Quota, pool: Pool) -> bool {
        quota.error.is_none()
            && quota
                .limits
                .iter()
                .any(|l| l.matches_pool(pool) && l.left == Some(0))
    }

    fn limit_until(quota_at: i64, refill: &str, now_sec: i64) -> Option<i64> {
        let until = refill
            .trim()
            .parse::<Timestamp>()
            .map_or(quota_at + DEFAULT_REST, Timestamp::as_second);
        (now_sec < until).then_some(until)
    }

    pub fn exhausted_at(quota: &Quota, pool: Pool, now: Timestamp) -> bool {
        Self::refill_at(quota, pool, now).is_some()
    }

    pub fn step_exhausted(quota: &Quota, step: Step) -> bool {
        match step {
            Step::Agy(pool, Way::Subscription) => Self::exhausted(quota, pool),
            _ => false,
        }
    }

    pub fn step_exhausted_at(quota: &Quota, step: Step, now: Timestamp) -> bool {
        match step {
            Step::Agy(pool, Way::Subscription) => Self::exhausted_at(quota, pool, now),
            _ => false,
        }
    }

    pub fn refill_at(quota: &Quota, pool: Pool, now: Timestamp) -> Option<i64> {
        if quota.error.is_some() {
            return None;
        }
        let now_sec = now.as_second();
        quota
            .limits
            .iter()
            .filter(|l| l.matches_pool(pool) && l.left == Some(0))
            .filter_map(|l| Self::limit_until(quota.at, &l.refill, now_sec))
            .max()
    }

    pub fn step_refill_at(quota: &Quota, step: Step, now: Timestamp) -> Option<i64> {
        match step {
            Step::Agy(pool, Way::Subscription) => Self::refill_at(quota, pool, now),
            _ => None,
        }
    }
}
