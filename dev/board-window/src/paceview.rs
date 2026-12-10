use crate::chart::Chart;
use crate::cmds::usage::figures::Figures;
use crate::cmds::usage::look::Pace;
use crate::cmds::usage::workday::Reserve;
use crate::cmds::usage::World;
use crate::curve::DAY_END;
use crate::gate::FREE_MS;
use crate::read::{quota, quota_history, settings, usage};
use crate::reader::gaterule::Mode;
use crate::reader::quota::{Limit, Quota, QuotaReading, Span};
use crate::reader::series::WeekSeries;
use crate::reader::sources::{Pool, Step, Way};
use crate::reader::usage::Usage;
use crate::usage::UsageCard;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use num_traits::ToPrimitive;
use serde_json::Value;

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
    limit
        .left
        .map(|left| f64::from(100_u8.saturating_sub(left)))
}

fn week_end(pool: Pool, quota: Option<&Quota>, history: &[QuotaReading]) -> Option<i64> {
    let fresh = quota
        .filter(|q| q.error.is_none())
        .and_then(|q| week_of(&q.limits, pool))
        .and_then(refill);
    fresh.or_else(|| {
        history
            .iter()
            .rev()
            .find_map(|r| week_of(&r.limits, pool).and_then(refill))
    })
}

fn week_points(
    pool: Pool,
    quota: Option<&Quota>,
    history: &[QuotaReading],
    start: i64,
    end: i64,
) -> Vec<[f64; 2]> {
    let mut raw: Vec<(i64, f64)> = history
        .iter()
        .filter(|r| r.at >= start && r.at <= end)
        .filter_map(|r| Some((r.at, used_of(week_of(&r.limits, pool)?)?)))
        .collect();
    raw.sort_by_key(|(at, _)| *at);
    if let Some(q) = quota.filter(|q| q.error.is_none() && q.at >= start && q.at <= end) {
        if let Some(used) = week_of(&q.limits, pool).and_then(used_of) {
            if raw.last().is_none_or(|(at, _)| q.at > *at) {
                raw.push((q.at, used));
            }
        }
    }
    raw.into_iter()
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

impl PaceView {
    pub fn of(read: &Value) -> Usage {
        match &read["pace"] {
            Value::Null => usage(read),
            v => serde_json::from_value(v.clone()).unwrap_or_else(|e| Usage {
                line: Err(format!("pace: {e}")),
                ..Usage::default()
            }),
        }
    }

    pub fn fill(read: &mut Value, tz: &TimeZone) {
        let Some(pool) = UsageCard::active_pool(&settings(read)) else {
            if let Some(all) = read.as_object_mut() {
                all.remove("pace");
            }
            return;
        };
        let now = Zoned::now().with_time_zone(tz.clone());
        let mut u = Self::pool(
            &usage(read),
            pool,
            quota(read).as_ref(),
            &quota_history(read),
            &now,
        );
        u.chart = Chart::of(read, &u, tz);
        read["pace"] = serde_json::to_value(&u).unwrap_or(Value::Null);
    }

    pub fn pool(
        claude: &Usage,
        pool: Pool,
        q: Option<&Quota>,
        history: &[QuotaReading],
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
        let unread = || {
            q.and_then(|q| q.error.clone())
                .unwrap_or_else(|| "not read yet".into())
        };
        let Some(end) = week_end(pool, q, history) else {
            return Usage {
                line: Err(unread()),
                ..base
            };
        };
        let start = end - WEEK;
        let points = week_points(pool, q, history, start, end);
        let Some(used) = points.last().map(|p| p[1]) else {
            return Usage {
                line: Err(unread()),
                ..base
            };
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
            points,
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
