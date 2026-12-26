use super::logs::{Logs, Row};
use super::pause::Pause;
use super::week::Reading;
use super::{World, WEEK};
use crate::cmds::devhome::DevHome;
use crate::reader::quota::{self, Limit, Span};
use crate::reader::sources::Pool;
use crate::session::quota::PoolQuota;
use jiff::Timestamp;
use std::collections::BTreeMap;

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
        let start = reset - WEEK;
        let mut points = BTreeMap::new();
        for r in quota::read_history(&state) {
            let t = r.at * 1000;
            if t < start || t > now {
                continue;
            }
            if let Some((u, at)) = Self::week_limit(&r.limits, pool) {
                if Reading::same_reset(Some(at), Some(reset)) {
                    points.insert(t, u);
                }
            }
        }
        let qt = quota.at * 1000;
        if qt >= start && qt <= now {
            points.insert(qt, used);
        }
        let mut walk: Vec<(i64, f64)> = points.into_iter().collect();
        if walk.last().is_none_or(|p| p.0 < now) {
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
        Some((one.used()?, reset.as_millisecond()))
    }
}
