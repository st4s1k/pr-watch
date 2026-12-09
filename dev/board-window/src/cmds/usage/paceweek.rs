use super::logs::{Logs, Row};
use super::pause::Pause;
use super::week::Reading;
use super::{World, WEEK};
use crate::cmds::devhome::DevHome;
use crate::reader::quota::{self, Limit, Span};
use crate::reader::sources::Pool;
use crate::session::quota::PoolQuota;
use jiff::Timestamp;

pub struct PaceWeek {
    pub used: f64,
    pub reset: i64,
    pub walk: Vec<(i64, f64)>,
    pub rest: Option<i64>,
    pub rows: Vec<Row>,
}

impl PaceWeek {
    pub fn claude(w: &World, now: i64) -> Option<PaceWeek> {
        let rows = Logs::new(w).since(now - WEEK);
        let (used, reset) = Reading::week_now(w, now, &rows)?;
        Some(PaceWeek {
            used,
            reset,
            walk: Pause::walk(w, &rows, used, reset, now),
            rest: None,
            rows,
        })
    }

    pub fn pool(w: &World, pool: Pool, now: i64) -> Option<PaceWeek> {
        let state = DevHome::of(&w.tools).join("state");
        let quota = quota::read_file(&state)?;
        let (used, reset) = Self::week_limit(&quota.limits, pool)?;
        if reset <= now {
            return None;
        }
        let mut walk: Vec<(i64, f64)> = quota::read_history(&state)
            .iter()
            .filter_map(|r| {
                let (used, at) = Self::week_limit(&r.limits, pool)?;
                Reading::same_reset(Some(at), Some(reset)).then_some((r.at * 1000, used))
            })
            .collect();
        walk.push((quota.at * 1000, used));
        walk.sort_by_key(|p| p.0);
        walk.dedup_by_key(|p| p.0);
        if walk.last().is_some_and(|p| p.0 < now) {
            walk.push((now, used));
        }
        let at = Timestamp::from_millisecond(now).ok()?;
        Some(PaceWeek {
            used,
            reset,
            walk,
            rest: PoolQuota::refill_at(&quota, pool, at).map(|sec| sec * 1000),
            rows: vec![],
        })
    }

    fn week_limit(limits: &[Limit], pool: Pool) -> Option<(f64, i64)> {
        let one = limits
            .iter()
            .find(|l| l.matches_pool(pool) && l.span == Span::Week)?;
        let reset = one.refill.trim().parse::<Timestamp>().ok()?;
        Some((100.0 - f64::from(one.left?), reset.as_millisecond()))
    }
}
