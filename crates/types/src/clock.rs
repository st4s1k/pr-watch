use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};

#[cfg(any(test, feature = "mocks"))]
use crate::clocks::{Clock, Sleeping};

pub const DAY: i64 = 86_400;

pub const LOCK_SLOW: i64 = 300;
pub const LOCK_STUCK: i64 = 600;
pub const AGE_OLD: i64 = 3 * 3600;
pub const READ_FRESH: u32 = 30;

#[cfg(any(test, feature = "mocks"))]
thread_local! {
    static FIXED: std::cell::Cell<Option<i64>> = const { std::cell::Cell::new(None) };
}

#[cfg(any(test, feature = "mocks"))]
pub fn fix(at: &str) {
    FIXED.set(parse(at));
}

pub fn now() -> i64 {
    #[cfg(any(test, feature = "mocks"))]
    if let Some(at) = FIXED.get() {
        return at;
    }
    pinned().unwrap_or_else(|| secs(SystemTime::now()))
}

pub fn secs(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

fn pinned() -> Option<i64> {
    std::env::var("PRW_NOW")
        .ok()
        .and_then(|fixed| parse(&fixed))
}

#[cfg(any(test, feature = "mocks"))]
pub struct FixedClock(pub i64);

#[cfg(any(test, feature = "mocks"))]
impl Clock for FixedClock {
    fn now(&self) -> i64 {
        self.0
    }

    fn begin(&self) -> Instant {
        begin()
    }

    fn elapsed(&self, _since: Instant) -> f64 {
        0.0
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::pending())
    }
}

pub fn local_offset(secs: i64) -> i64 {
    let fixed = std::env::var("PRW_ZONE_OFFSET_MINUTES")
        .ok()
        .and_then(|minutes| minutes.parse::<i64>().ok());
    fixed.map_or_else(
        || {
            Local
                .timestamp_opt(secs, 0)
                .single()
                .map_or(0, |at| i64::from(at.offset().fix().local_minus_utc()))
        },
        |minutes| minutes * 60,
    )
}

pub fn local_minutes(secs: i64) -> u32 {
    let local = (secs + local_offset(secs)).rem_euclid(DAY);
    u32::try_from(local / 60).unwrap_or(0) % (24 * 60)
}

pub fn local_time(secs: i64) -> String {
    let minutes = local_minutes(secs);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub fn real(secs: f64) -> Duration {
    Duration::from_secs_f64(secs / scale())
}

pub fn begin() -> Instant {
    Instant::now()
}

pub fn elapsed(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * scale()
}

pub fn seconds_since(began: Instant) -> i64 {
    if pinned().is_some() {
        return 0;
    }
    let spent = Duration::from_secs_f64(elapsed(began).max(0.0) + 0.5);
    i64::try_from(spent.as_secs()).unwrap_or(0)
}

fn scale() -> f64 {
    std::env::var("PRW_TIME_SCALE")
        .ok()
        .and_then(|scale| scale.parse::<f64>().ok())
        .filter(|scale| *scale > 0.0)
        .unwrap_or(1.0)
}

pub fn stamp(secs: i64) -> String {
    DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

pub fn file_stamp(secs: i64) -> String {
    stamp(secs).replace([':', '-'], "")
}

pub fn parse_file_stamp(text: &str) -> Option<i64> {
    NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%SZ")
        .ok()
        .map(|at| at.and_utc().timestamp())
}

pub fn utc_time(secs: i64) -> String {
    zoned(secs, local_offset(secs))
}

fn zoned(secs: i64, offset: i64) -> String {
    let utc = format!("{} UTC", &stamp(secs)[11..16]);
    let minutes = offset / 60;
    if minutes == 0 {
        return utc;
    }
    let local = (secs + minutes * 60).rem_euclid(DAY) / 60;
    let (hours, rest) = (minutes.abs() / 60, minutes.abs() % 60);
    let zone = if rest == 0 {
        format!("{hours}")
    } else {
        format!("{hours}:{rest:02}")
    };
    format!(
        "{utc} ({:02}:{:02} GMT{}{zone})",
        local / 60,
        local % 60,
        if minutes > 0 { '+' } else { '-' }
    )
}

pub fn wall_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

pub fn stamp_ms(ms: i64) -> String {
    let whole = stamp(ms.div_euclid(1000));
    format!("{}.{:03}Z", &whole[..19], ms.rem_euclid(1000))
}

pub fn parse_ms(text: &str) -> Option<i64> {
    let (whole, fraction) = match text.len() {
        24 => (
            format!("{}Z", text.get(..19)?),
            text.get(20..23)?.parse::<i64>().ok()?,
        ),
        _ => (text.to_string(), 0),
    };
    Some(parse(&whole)? * 1000 + fraction)
}

pub fn day(secs: i64) -> String {
    stamp(secs)[..10].to_string()
}

pub fn parse(text: &str) -> Option<i64> {
    match text.len() {
        10 => NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .ok()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .map(|at| at.and_utc().timestamp()),
        20 => NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%SZ")
            .ok()
            .map(|at| at.and_utc().timestamp()),
        _ => None,
    }
}

pub fn parse_naive(text: &str) -> Option<i64> {
    let prefix = text.get(..19)?;
    NaiveDateTime::parse_from_str(prefix, "%Y-%m-%dT%H:%M:%S")
        .ok()
        .map(|at| at.and_utc().timestamp())
}

pub fn ymd(day: i64) -> (i32, u32, u32) {
    let date = DateTime::from_timestamp(day * DAY, 0)
        .unwrap_or_default()
        .date_naive();
    (date.year(), date.month(), date.day())
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAYS_LONG: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

pub fn when(secs: i64, now: i64) -> String {
    let (moment, today) = (secs + local_offset(secs), now + local_offset(now));
    let (day, then) = (moment.div_euclid(DAY), today.div_euclid(DAY));
    let at = clock_of(moment);
    match then - day {
        0 => at,
        1 => format!("yesterday {at}"),
        -1 => format!("tomorrow {at}"),
        far if far.abs() < 7 => format!("{} {at}", WEEKDAYS[weekday_index(day)]),
        _ => format!("{} {at}", dated(day, then)),
    }
}

fn weekday_index(day: i64) -> usize {
    usize::try_from((day + 3).rem_euclid(7)).unwrap_or_default()
}

pub fn week_monday(secs: i64) -> String {
    let day = (secs + local_offset(secs)).div_euclid(DAY);
    let monday = day - i64::try_from(weekday_index(day)).unwrap_or(0);
    let (year, month, day) = ymd(monday);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn parse_rfc3339(text: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|when| when.timestamp())
}

pub fn weekday(text: &str) -> Option<String> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|when| when.format("%a %-d %b").to_string())
}

pub fn short_date(text: &str, now: i64) -> Option<String> {
    let (now_year, _, _) = ymd((now + local_offset(now)).div_euclid(DAY));
    if let Ok(when) = DateTime::parse_from_rfc3339(text) {
        let fmt = if when.year() == now_year {
            "%-d %b"
        } else {
            "%-d %b %Y"
        };
        return Some(when.format(fmt).to_string());
    }
    let secs = parse(text)?;
    let (year, month, day) = ymd(secs.div_euclid(DAY));
    let month = month_name(month);
    let short_month = if month == "Sept" { "Sep" } else { month };
    if year == now_year {
        Some(format!("{day} {short_month}"))
    } else {
        Some(format!("{day} {short_month} {year}"))
    }
}

fn month_name(month: u32) -> &'static str {
    MONTHS[usize::try_from(month)
        .unwrap_or(1)
        .saturating_sub(1)
        .min(11)]
}

fn dated(day: i64, then: i64) -> String {
    let (year, month, number) = ymd(day);
    let year = if ymd(then).0 == year {
        String::new()
    } else {
        format!(" {year}")
    };
    format!("{number} {}{year}", month_name(month))
}

pub fn day_name(secs: i64, now: i64) -> String {
    let (moment, today) = (secs + local_offset(secs), now + local_offset(now));
    let (day, then) = (moment.div_euclid(DAY), today.div_euclid(DAY));
    match then - day {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => format!("{} {}", WEEKDAYS_LONG[weekday_index(day)], dated(day, then)),
    }
}

pub fn last_workday(now: i64) -> String {
    let today = (now + local_offset(now)).div_euclid(DAY);
    let back = match weekday_index(today) {
        0 => 3,
        6 => 2,
        _ => 1,
    };
    let day = today - back;
    let (_, month, number) = ymd(day);
    format!(
        "{} {number} {}",
        WEEKDAYS_LONG[weekday_index(day)],
        month_name(month)
    )
}

pub fn long(secs: i64) -> String {
    let moment = secs + local_offset(secs);
    let day = moment.div_euclid(DAY);
    let (_, month, number) = ymd(day);
    format!(
        "{} {number} {} {}",
        WEEKDAYS[weekday_index(day)],
        month_name(month),
        clock_of(moment)
    )
}

pub fn month_day_time(secs: i64) -> String {
    let moment = secs + local_offset(secs);
    let (_, month, number) = ymd(moment.div_euclid(DAY));
    format!("{} {number} {}", month_name(month), clock_of(moment))
}

fn clock_of(moment: i64) -> String {
    let rest = moment.rem_euclid(DAY);
    format!("{:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

const SPAN_UNITS: [(i64, &str, i64); 4] = [
    (60, "min", 60),
    (3600, "h", 24),
    (86400, "d", 7),
    (604_800, "w", i64::MAX),
];

fn span_unit(secs: i64) -> (i64, &'static str) {
    let (size, unit, _) = SPAN_UNITS
        .iter()
        .find(|(size, _, top)| (secs + size / 2) / size < *top)
        .unwrap_or(&SPAN_UNITS[SPAN_UNITS.len() - 1]);
    (*size, unit)
}

pub fn span(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 60 {
        return format!("{secs} s");
    }
    let (size, unit) = span_unit(secs);
    format!("{} {unit}", (secs + size / 2) / size)
}

pub fn minute_span(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 60 {
        return format!("{} min", (secs + 30) / 60);
    }
    span(secs)
}

pub fn span_change(secs: i64) -> Duration {
    let secs = secs.max(0);
    if secs < 60 {
        return Duration::from_secs(1);
    }
    let (size, _) = span_unit(secs);
    let wait = size - (secs + size / 2) % size;
    Duration::from_secs(u64::try_from(wait).unwrap_or(1))
}

pub fn held(secs: i64) -> String {
    let secs = secs.max(0);
    let (minutes, hours) = (secs / 60, secs / 3600);
    if hours > 0 {
        format!("{hours} h {:02} min", minutes % 60)
    } else if minutes > 0 {
        format!("{minutes} min {:02} s", secs % 60)
    } else {
        format!("{secs} s")
    }
}

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
