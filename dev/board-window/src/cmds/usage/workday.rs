// Your average work day and usual end of day (twin of usage/workday.ts), for auto (daily): the last 28 whole days before
// today (this Mac's time), Monday to Friday, the replies that are not the runners' (their own sessions and PR Watch's), in
// % of the week. Worked out once a day and kept in usage/usage-workday.json ({date, day, weekend, end}), so the gate does not read 4
// weeks of logs at each look.
use super::logs::Row;
use super::series::is_runner;
use super::HOUR;
use crate::clock::Clock;
use crate::curve::DAY_END;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

pub const DAYS: i64 = 28; // the weeks it learns from
const WORK_DAYS: i64 = 5; // Mon-Fri: weekday() under it; Sat-Sun is the rest
const DONE: f64 = 0.9; // the day's use is done when this much of it is spent

/// The work day and the weekend day (% of the week) and the usual end of day (hours) the gate works with
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Workday {
    pub day: f64,
    pub weekend: f64,
    pub end: f64,
}

/// The date of a moment on this Mac as a day number (days since 1970-01-01)
fn local_day(ms: i64, tz: &TimeZone) -> i64 {
    let date: Date = Clock::date_of(ms, tz).unwrap_or(Date::constant(1970, 1, 1));
    date.at(0, 0, 0, 0).to_zoned(TimeZone::UTC).map_or(0, |z| z.timestamp().as_second().div_euclid(86400))
}

/// Monday 0 to Sunday 6 of a day number (day 0, 1970-01-01, was a Thursday)
fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// Whether a day number is a work day (Mon-Fri) or, when `weekend`, a weekend day (Sat-Sun)
fn counts(day: i64, weekend: bool) -> bool {
    (weekday(day) < WORK_DAYS) != weekend
}

/// The average work day (`weekend`: weekend day) in % of the week: the units of `rows` that are not the runners' (`ids`), on
/// Mon-Fri (Sat-Sun) of the last 28 days before today, over `per_pct` (units in 1 % of the week), over the days counted from
/// the first row's date. None with no rows there or no `per_pct`
pub fn average(rows: &[Row], root: &str, ids: &HashSet<String>, per_pct: f64, weekend: bool, now: i64, tz: &TimeZone) -> Option<f64> {
    let today = local_day(now, tz);
    let seen: Vec<(&Row, i64)> = rows.iter().map(|r| (r, local_day(r.at, tz))).filter(|(_, d)| today - DAYS <= *d && *d < today).collect();
    if seen.is_empty() || per_pct == 0.0 {
        return None;
    }
    let begin = seen.iter().map(|(_, d)| *d).min()?;
    let days = (0..today - begin).filter(|i| counts(begin + i, weekend)).count();
    let spent: f64 = seen.iter().filter(|(r, d)| counts(*d, weekend) && !is_runner(&r.path, root, ids)).map(|(r, _)| r.units).sum();
    (days > 0).then(|| spent / per_pct / days as f64)
}

/// Your usual end of day, in hours: for each Mon-Fri of the last 28 days before today with use of your own, the hour of the
/// first reply by which 90 % of that day's units are spent, averaged. None with no such day
pub fn end_hour(rows: &[Row], root: &str, ids: &HashSet<String>, now: i64, tz: &TimeZone) -> Option<f64> {
    let today = local_day(now, tz);
    let mut days: BTreeMap<i64, Vec<&Row>> = BTreeMap::new();
    for r in rows {
        let day = local_day(r.at, tz);
        if day < today - DAYS || day >= today || weekday(day) >= WORK_DAYS || is_runner(&r.path, root, ids) {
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
                let midnight = Clock::date_of(r.at, tz).and_then(|d| Clock::at(d, 0, 0, tz)).unwrap_or(r.at);
                ends.push((r.at - midnight) as f64 / HOUR as f64);
                break;
            }
        }
    }
    (!ends.is_empty()).then(|| ends.iter().sum::<f64>() / ends.len() as f64)
}

/// The work day and weekend day (%) and the usual end of day as of today: the file's (`kept`) when it is from today (this Mac's
/// date), has a day and a weekend day or none learned (a file without an end gives 18:00), else `compute()`'s; `write` gets
/// the file's new content when it has a day, a weekend day or an end
pub fn learned(today: &str, kept: Option<&Value>, compute: impl FnOnce() -> (Option<f64>, Option<f64>, Option<f64>), write: impl FnOnce(Value)) -> (Option<f64>, Option<f64>, f64) {
    let known = |f: &Value, key: &str| f.get(key).is_some_and(|d| d.is_number() || d.is_null());
    if let Some(file) = kept.filter(|f| f["date"] == json!(today) && known(f, "day") && known(f, "weekend")) {
        return (file["day"].as_f64(), file["weekend"].as_f64(), file["end"].as_f64().unwrap_or(DAY_END));
    }
    let (day, weekend, end) = compute();
    if day.is_some() || weekend.is_some() || end.is_some() {
        write(json!({"date": today, "day": day, "weekend": weekend, "end": end.unwrap_or(DAY_END)}));
    }
    (day, weekend, end.unwrap_or(DAY_END))
}
