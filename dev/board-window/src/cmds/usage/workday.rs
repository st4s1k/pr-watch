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

pub struct Workday;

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
        compute: impl FnOnce() -> Option<f64>,
        write: impl FnOnce(Value),
    ) -> f64 {
        if let Some(file) = kept.filter(|f| f["date"] == json!(today)) {
            return file["end"].as_f64().unwrap_or(DAY_END);
        }
        let end = compute();
        if let Some(end) = end {
            write(json!({"date": today, "end": end}));
        }
        end.unwrap_or(DAY_END)
    }

    pub fn end(w: &World, now: i64) -> f64 {
        let file = w.usage("usage-workday.json");
        let today = Timestamp::from_millisecond(now)
            .map(|t| t.to_zoned(w.tz.clone()).strftime("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let compute = || {
            let runners = Runners::of(w, now - DAYS * DAY);
            let rows = Logs::new(w).since(now - (DAYS + 1) * DAY);
            Workday::end_hour(&rows, &runners, now, &w.tz)
        };
        Workday::learned(&today, w.json(&file).as_ref(), compute, |v| {
            w.put(&file, &v);
        })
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
        Reserve::of(own, now, reset, g.keep_day, Workday::end(w, now), &w.tz)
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
