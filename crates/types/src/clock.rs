use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, Offset, TimeZone};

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
    std::env::var("PRW_NOW")
        .ok()
        .and_then(|fixed| parse(&fixed))
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
        })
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

fn scale() -> f64 {
    std::env::var("PRW_TIME_SCALE")
        .ok()
        .and_then(|scale| scale.parse::<f64>().ok())
        .filter(|scale| *scale > 0.0)
        .unwrap_or(1.0)
}

pub fn stamp(secs: i64) -> String {
    let Civil { year, month, day } = Civil::of_days(secs.div_euclid(DAY));
    let rest = secs.rem_euclid(DAY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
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
    let number = |from: usize, to: usize| -> Option<i64> { text.get(from..to)?.parse().ok() };
    if text.len() != 10 && text.len() != 20 {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    if text.get(4..5)? != "-" || text.get(7..8)? != "-" || !(1..=12).contains(&month) {
        return None;
    }
    if !(1..=31).contains(&day) {
        return None;
    }
    let mut secs = Civil { year, month, day }.days() * DAY;
    if text.len() == 20 {
        if text.get(10..11)? != "T" || text.get(19..20)? != "Z" {
            return None;
        }
        secs += number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?;
    }
    Some(secs)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

impl Civil {
    pub fn of_days(days: i64) -> Civil {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        Civil {
            year: yoe + era * 400 + i64::from(month <= 2),
            month,
            day,
        }
    }

    fn days(self) -> i64 {
        let year = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        };
        let era = year.div_euclid(400);
        let yoe = year.rem_euclid(400);
        let doy =
            (153 * (if self.month > 2 {
                self.month - 3
            } else {
                self.month + 9
            }) + 2)
                / 5
                + self.day
                - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }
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
    let Civil { year, month, day } = Civil::of_days(monday);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn parse_rfc3339(text: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|when| when.timestamp())
}

pub fn weekday(text: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|when| when.format("%a %-d %b").to_string())
}

pub fn short_date(text: &str, now: i64) -> Option<String> {
    let now_year = Civil::of_days((now + local_offset(now)).div_euclid(DAY)).year;
    if let Ok(when) = chrono::DateTime::parse_from_rfc3339(text) {
        let year = i64::from(chrono::Datelike::year(&when));
        let fmt = if year == now_year {
            "%-d %b"
        } else {
            "%-d %b %Y"
        };
        return Some(when.format(fmt).to_string());
    }
    let secs = parse(text)?;
    let civil = Civil::of_days(secs.div_euclid(DAY));
    let month = MONTHS[usize::try_from(civil.month).ok()?.checked_sub(1)?];
    let short_month = if month == "Sept" { "Sep" } else { month };
    if civil.year == now_year {
        Some(format!("{} {short_month}", civil.day))
    } else {
        Some(format!("{} {short_month} {}", civil.day, civil.year))
    }
}

fn month_name(month: i64) -> &'static str {
    MONTHS[usize::try_from(month).unwrap_or_default() - 1]
}

fn dated(day: i64, then: i64) -> String {
    let Civil {
        year,
        month,
        day: number,
    } = Civil::of_days(day);
    let other = Civil::of_days(then).year != year;
    let year = if other {
        format!(" {year}")
    } else {
        String::new()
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
    let Civil {
        month, day: number, ..
    } = Civil::of_days(day);
    format!(
        "{} {number} {}",
        WEEKDAYS_LONG[weekday_index(day)],
        month_name(month)
    )
}

pub fn long(secs: i64) -> String {
    let moment = secs + local_offset(secs);
    let day = moment.div_euclid(DAY);
    let Civil {
        day: number, month, ..
    } = Civil::of_days(day);
    format!(
        "{} {number} {} {}",
        WEEKDAYS[weekday_index(day)],
        month_name(month),
        clock_of(moment)
    )
}

pub fn month_day_time(secs: i64) -> String {
    let moment = secs + local_offset(secs);
    let Civil {
        day: number, month, ..
    } = Civil::of_days(moment.div_euclid(DAY));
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
