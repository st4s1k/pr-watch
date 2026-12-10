use super::builds::Builds;
use super::logs::{Logs, Row};
use super::runners::Runners;
use super::{World, DAY, HOUR, WEEK};
use crate::clock::Clock;
use crate::curve::DAY_END;
use crate::reader::gaterule::Gate;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const DAYS: i64 = 28;
const WORK_DAYS: i64 = 5;
const DONE: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Workday {
    pub day: f64,
    pub weekend: f64,
    pub end: f64,
}

impl Workday {
    fn local_day(ms: i64, tz: &TimeZone) -> i64 {
        let date: Date = Clock::date_of(ms, tz).unwrap_or(Date::constant(1970, 1, 1));
        date.at(0, 0, 0, 0)
            .to_zoned(TimeZone::UTC)
            .map_or(0, |z| z.timestamp().as_second().div_euclid(86400))
    }

    fn weekday(day: i64) -> i64 {
        (day + 3).rem_euclid(7)
    }

    fn counts(day: i64, weekend: bool) -> bool {
        (Workday::weekday(day) < WORK_DAYS) != weekend
    }

    pub fn average(
        rows: &[Row],
        runners: &Runners,
        per_pct: f64,
        weekend: bool,
        now: i64,
        tz: &TimeZone,
    ) -> Option<f64> {
        let today = Workday::local_day(now, tz);
        let seen: Vec<(&Row, i64)> = rows
            .iter()
            .map(|r| (r, Workday::local_day(r.at, tz)))
            .filter(|(_, d)| today - DAYS <= *d && *d < today)
            .collect();
        if seen.is_empty() || per_pct == 0.0 {
            return None;
        }
        let begin = seen.iter().map(|(_, d)| *d).min()?;
        let days = (0..today - begin)
            .filter(|i| Workday::counts(begin + i, weekend))
            .count();
        let spent: f64 = seen
            .iter()
            .filter(|(r, d)| Workday::counts(*d, weekend) && !runners.has(&r.path))
            .map(|(r, _)| r.units)
            .sum();
        (days > 0).then(|| spent / per_pct / days.to_f64().unwrap_or_default())
    }

    pub fn end_hour(rows: &[Row], runners: &Runners, now: i64, tz: &TimeZone) -> Option<f64> {
        let today = Workday::local_day(now, tz);
        let mut days: BTreeMap<i64, Vec<&Row>> = BTreeMap::new();
        for r in rows {
            let day = Workday::local_day(r.at, tz);
            if day < today - DAYS
                || day >= today
                || Workday::weekday(day) >= WORK_DAYS
                || runners.has(&r.path)
            {
                continue;
            }
            days.entry(day).or_default().push(r);
        }
        let mut ends = vec![];
        for mut mine in days.into_values() {
            let total: f64 = mine.iter().map(|r| r.units).sum();
            if total <= 0.0 {
                continue;
            }
            mine.sort_by_key(|r| r.at);
            let mut spent = 0.0;
            for r in mine {
                spent += r.units;
                if spent >= DONE * total {
                    let midnight = Clock::date_of(r.at, tz)
                        .and_then(|d| Clock::at(d, 0, 0, tz))
                        .unwrap_or(r.at);
                    let since = (r.at - midnight).to_f64()?;
                    ends.push(since / HOUR.to_f64()?);
                    break;
                }
            }
        }
        (!ends.is_empty())
            .then(|| ends.iter().sum::<f64>() / ends.len().to_f64().unwrap_or_default())
    }

    fn learned(
        today: &str,
        kept: Option<&Value>,
        compute: impl FnOnce() -> (Option<f64>, Option<f64>, Option<f64>),
        write: impl FnOnce(Value),
    ) -> (Option<f64>, Option<f64>, f64) {
        let known = |f: &Value, key: &str| f.get(key).is_some_and(|d| d.is_number() || d.is_null());
        if let Some(file) =
            kept.filter(|f| f["date"] == json!(today) && known(f, "day") && known(f, "weekend"))
        {
            return (
                file["day"].as_f64(),
                file["weekend"].as_f64(),
                file["end"].as_f64().unwrap_or(DAY_END),
            );
        }
        let (day, weekend, end) = compute();
        if day.is_some() || weekend.is_some() || end.is_some() {
            write(
                json!({"date": today, "day": day, "weekend": weekend, "end": end.unwrap_or(DAY_END)}),
            );
        }
        (day, weekend, end.unwrap_or(DAY_END))
    }

    pub fn now(w: &World, now: i64) -> Workday {
        let file = w.usage("usage-workday.json");
        let today = Timestamp::from_millisecond(now)
            .map(|t| t.to_zoned(w.tz.clone()).strftime("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let compute = || {
            let runners = Runners::of(w, now - DAYS * DAY);
            let rows = Logs::new(w).since(now - (DAYS + 1) * DAY);
            let per_pct = w
                .json(&w.usage("usage-calibration.json"))
                .and_then(|c| c["week_per_pct"].as_f64())
                .filter(|p| *p != 0.0);
            let mean = |weekend| {
                per_pct.and_then(|p| Workday::average(&rows, &runners, p, weekend, now, &w.tz))
            };
            (
                mean(false),
                mean(true),
                Workday::end_hour(&rows, &runners, now, &w.tz),
            )
        };
        let (day, weekend, end) = Workday::learned(&today, w.json(&file).as_ref(), compute, |v| {
            w.put(&file, &v);
        });
        let keep = Gate::default().keep_day;
        Workday {
            day: day.unwrap_or(keep),
            weekend: weekend.unwrap_or(keep),
            end,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Reserve {
    pub per_day: f64,
    pub days_left: f64,
    pub kept: f64,
    pub keep_day: f64,
    pub measured: bool,
    #[serde(default)]
    pub end: Option<f64>,
    #[serde(default)]
    pub pool: bool,
}

impl Reserve {
    pub fn of(own: f64, now: i64, reset: i64, keep_day: f64, end: f64, tz: &TimeZone) -> Reserve {
        let days = |ms: i64| ms.to_f64().unwrap_or_default() / DAY.to_f64().unwrap_or(1.0);
        let days_gone = days(now - (reset - WEEK)).max(1.0);
        let days_left = days(reset - now).max(0.0);
        let per_day = own / days_gone;
        if own > 0.0 {
            return Reserve {
                per_day,
                days_left,
                kept: (per_day * days_left).clamp(0.0, 100.0),
                keep_day,
                measured: true,
                end: Some(end),
                pool: false,
            };
        }
        Reserve {
            per_day: 0.0,
            days_left,
            kept: Clock::kept_left(now, reset, end, keep_day, None, 100.0, tz).unwrap_or(0.0),
            keep_day,
            measured: false,
            end: Some(end),
            pool: false,
        }
    }

    pub fn now(w: &World, rows: &[Row], used: f64, reset: i64, now: i64, g: &Gate) -> Reserve {
        let own = used - Builds::now(w, rows, used, reset, now);
        Reserve::of(own, now, reset, g.keep_day, Workday::now(w, now).end, &w.tz)
    }

    pub fn pool(now: i64, reset: i64, keep_day: f64, end: f64, tz: &TimeZone) -> Reserve {
        Reserve {
            per_day: 0.0,
            days_left: Clock::workdays_left(now, reset, end, tz)
                .and_then(|n| n.to_f64())
                .unwrap_or_default(),
            kept: Clock::kept_left(now, reset, end, keep_day, None, 100.0, tz).unwrap_or(0.0),
            keep_day,
            measured: false,
            end: Some(end),
            pool: true,
        }
    }

    fn said(x: f64) -> String {
        let text = format!("{x:.1}");
        text.strip_suffix(".0").unwrap_or(&text).to_string()
    }

    pub fn words(&self) -> String {
        if self.pool {
            format!(
                "{} work days left, {} % kept",
                Reserve::said(self.days_left),
                Reserve::said(self.kept)
            )
        } else if self.measured {
            format!(
                "own sessions {} % a day, {} days left, {} % kept",
                Reserve::said(self.per_day),
                Reserve::said(self.days_left),
                Reserve::said(self.kept)
            )
        } else {
            format!(
                "no own use yet this week, {} % a work day kept",
                Reserve::said(self.keep_day)
            )
        }
    }
}

#[cfg(test)]
#[path = "tests/workday.rs"]
mod tests;
