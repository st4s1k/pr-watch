use crate::chart::Chart;
use crate::cmds::usage::figures::Figures;
use crate::cmds::usage::look::Pace;
use crate::cmds::usage::workday::Reserve;
use crate::cmds::usage::World;
use crate::curve::DAY_END;
use crate::gate::FREE_MS;
use crate::reader::gaterule::Mode;
use crate::reader::quota::{Limit, Quota, QuotaReading, Span};
use crate::reader::series::{AgySplit, WeekSeries};
use crate::reader::sources::{Pool, Step, Way};
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::usage::UsageCard;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use num_traits::ToPrimitive;
use serde_json::Value;
use std::sync::Arc;

const WEEK: i64 = 7 * 24 * 3600;

pub struct PaceView;

fn week_of(limits: &[Limit], pool: Pool) -> Option<&Limit> {
    limits
        .iter()
        .find(|l| l.matches_pool(pool) && l.span == Span::Week)
}

fn refill(limit: &Limit) -> Option<i64> {
    limit
        .refill
        .parse::<Timestamp>()
        .ok()
        .map(Timestamp::as_second)
}

fn used_of(limit: &Limit) -> Option<f64> {
    limit.used()
}

fn unstarted(limit: &Limit) -> bool {
    limit.refill.is_empty() && used_of(limit).is_some_and(|used| used <= 0.0)
}

pub(crate) fn week_end(pool: Pool, quota: Option<&Quota>, history: &[QuotaReading]) -> Option<i64> {
    let read = quota
        .filter(|q| q.error.is_none())
        .and_then(|q| week_of(&q.limits, pool));
    if read.is_some_and(unstarted) {
        return None;
    }
    read.and_then(refill).or_else(|| {
        history
            .iter()
            .rev()
            .find_map(|r| week_of(&r.limits, pool).and_then(refill))
    })
}

fn same_week(limit: &Limit, end: i64) -> bool {
    refill(limit).is_none_or(|r| (r - end).abs() <= 60)
}

pub fn raw_week_points(
    pool: Pool,
    quota: Option<&Quota>,
    history: &[QuotaReading],
    start: i64,
    end: i64,
) -> Vec<(i64, f64)> {
    let mut raw: Vec<(i64, f64)> = history
        .iter()
        .filter(|r| r.at >= start && r.at <= end)
        .filter_map(|r| {
            let limit = week_of(&r.limits, pool)?;
            same_week(limit, end).then_some((r.at, used_of(limit)?))
        })
        .collect();
    raw.sort_by_key(|(at, _)| *at);
    if let Some(q) = quota.filter(|q| q.error.is_none() && q.at >= start && q.at <= end) {
        if let Some(used) = week_of(&q.limits, pool)
            .filter(|l| same_week(l, end))
            .and_then(used_of)
        {
            if raw.last().is_none_or(|(at, _)| q.at > *at) {
                raw.push((q.at, used));
            }
        }
    }
    raw
}

fn week_points(
    pool: Pool,
    quota: Option<&Quota>,
    history: &[QuotaReading],
    start: i64,
    end: i64,
) -> Vec<[f64; 2]> {
    raw_week_points(pool, quota, history, start, end)
        .into_iter()
        .map(|(at, used)| {
            let gone = (at - start).to_f64().unwrap_or(0.0);
            [
                (gone / WEEK.to_f64().unwrap_or(1.0) * 100.0).clamp(0.0, 100.0),
                used,
            ]
        })
        .collect()
}

fn said(at: i64, pattern: &str, tz: &TimeZone) -> String {
    Timestamp::from_second(at).map_or_else(
        |_| String::new(),
        |t| t.to_zoned(tz.clone()).strftime(pattern).to_string(),
    )
}

fn unread(pool: Pool, q: Option<&Quota>) -> String {
    match q {
        Some(Quota {
            error: Some(why), ..
        }) => why.clone(),
        Some(q) if week_of(&q.limits, pool).is_some_and(unstarted) => {
            "No week runs yet: it starts with the first use.".into()
        }
        _ => "not read yet".into(),
    }
}

impl PaceView {
    pub fn fill(read: &mut Value, tz: &TimeZone) {
        let mut snap = Snapshot::of(read);
        Self::fill_snapshot(&mut snap, tz);
        read["pace"] = serde_json::to_value(snap.pace.as_ref()).unwrap_or(Value::Null);
    }

    pub fn fill_snapshot(snap: &mut Snapshot, tz: &TimeZone) {
        let Some(pool) = UsageCard::active_pool(&snap.settings) else {
            snap.pace = Arc::new(None);
            return;
        };
        let now = Zoned::now().with_time_zone(tz.clone());
        let mut u = Self::pool_with_split(
            &snap.usage,
            pool,
            snap.quota.as_ref().as_ref(),
            &snap.quota_history,
            (*snap.agy_series).clone(),
            &now,
        );
        u.chart = Chart::of_snap(snap, &u, tz);
        snap.pace = Arc::new(Some(u));
    }

    pub fn pool(
        claude: &Usage,
        pool: Pool,
        q: Option<&Quota>,
        history: &[QuotaReading],
        now: &Zoned,
    ) -> Usage {
        Self::pool_with_split(claude, pool, q, history, None, now)
    }

    pub fn pool_with_split(
        claude: &Usage,
        pool: Pool,
        q: Option<&Quota>,
        history: &[QuotaReading],
        split: Option<AgySplit>,
        now: &Zoned,
    ) -> Usage {
        let base = Usage {
            gate: claude.gate.clone(),
            held: claude
                .pools
                .get(Step::Agy(pool, Way::Subscription).word())
                .cloned(),
            pool: Some(pool),
            ..Usage::default()
        };
        let Some(end) = week_end(pool, q, history) else {
            return Usage {
                line: Err(unread(pool, q)),
                ..base
            };
        };
        let start = end - WEEK;
        let split = split
            .filter(|sp| !sp.points.is_empty())
            .unwrap_or_else(|| AgySplit {
                points: week_points(pool, q, history, start, end),
                ..AgySplit::default()
            });
        let Some(used) = split.points.last().map(|p| p[1]) else {
            return Usage {
                line: Err(unread(pool, q)),
                ..base
            }
            .paced(Some((start, end)), now);
        };
        let tz = now.time_zone();
        let at = now.timestamp().as_second();
        let calendar = ((at - start).to_f64().unwrap_or(0.0) / WEEK.to_f64().unwrap_or(1.0)
            * 100.0)
            .clamp(0.0, 100.0);
        let five = q
            .filter(|q| q.error.is_none())
            .and_then(|q| {
                q.limits
                    .iter()
                    .find(|l| l.matches_pool(pool) && l.span == Span::FiveHours)
            })
            .filter(|l| l.left.is_some());
        let free = (FREE_MS / 1000.0).round().to_i64().unwrap_or(0);
        let reserve = (base.gate.mode == Mode::Workdays).then(|| {
            let day_end = claude
                .line()
                .and_then(|l| l.reserve)
                .and_then(|r| r.end)
                .unwrap_or(DAY_END);
            Reserve::pool(at * 1000, end * 1000, base.gate.keep_day, day_end, tz)
        });
        let line = Figures {
            window: five.and_then(used_of),
            window_resets: five
                .and_then(refill)
                .map_or(String::new(), |r| said(r, "%H:%M", tz)),
            window_reset_at: five.and_then(refill).map(|r| r * 1000),
            week: used,
            week_resets: said(end, "%a %d %H:%M", tz),
            week_used: Some(used),
            calendar: Some(calendar),
            pace: Pace::side(used, calendar),
            opens: said(end - free, "%a %H:%M", tz),
            free: at >= end - free,
            reserve,
            read_at: q.map_or(String::new(), |q| said(q.at, "%a %H:%M", tz)),
            ..Figures::default()
        };
        let series = WeekSeries {
            points: split.points,
            builds: split.builds,
            prwatch: split.prwatch,
            falls: split.falls,
            opens: (WEEK - free).to_f64().unwrap_or(0.0) / WEEK.to_f64().unwrap_or(1.0) * 100.0,
            start: World::iso(start * 1000),
            ..WeekSeries::default()
        };
        Usage {
            line: Ok(line),
            series: Ok(Some(series)),
            ..base
        }
        .paced(Some((start, end)), now)
    }
}
