//! Now and stamps. `PRW_NOW` fixes the time for tests: `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD` (midnight).
//! All stamps are UTC seconds since 1970; a day is a `YYYY-MM-DD` string.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, Offset, TimeZone};

pub const DAY: i64 = 86_400;

/// A "reviewing" lock with no update for this long is slow, then stuck (the old server's `LOCK_SLOW`, `LOCK_STUCK`).
pub const LOCK_SLOW: i64 = 300;
pub const LOCK_STUCK: i64 = 600;
/// A card's age turns amber after this (the old server's `AGE_OLD`).
pub const AGE_OLD: i64 = 3 * 3600;

/// Seconds since 1970 now, or what `PRW_NOW` says.
pub fn now() -> i64 {
    std::env::var("PRW_NOW")
        .ok()
        .and_then(|fixed| parse(&fixed))
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
        })
}

/// Seconds the local zone is ahead of UTC at `secs` (the system's zone). `PRW_ZONE_OFFSET_MINUTES` fixes the zone for
/// tests, the same on all three systems.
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

/// Minutes since midnight in local time at `secs`.
pub fn local_minutes(secs: i64) -> u32 {
    let local = (secs + local_offset(secs)).rem_euclid(DAY);
    u32::try_from(local / 60).unwrap_or(0) % (24 * 60)
}

/// The local time of day at `secs`, as `09:05`.
pub fn local_time(secs: i64) -> String {
    let minutes = local_minutes(secs);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The real time that `secs` of the clock's time take: `PRW_TIME_SCALE=120` makes a minute half a second, so a test
/// of intervals needs no long sleep; `PRW_TIME_SCALE=0.001` slows it, so a loaded Mac never outruns a short window.
pub fn real(secs: f64) -> Duration {
    Duration::from_secs_f64(secs / scale())
}

/// The moment a stretch of real time starts, for `elapsed` and a timer to read.
#[allow(clippy::disallowed_methods)] // core owns the outside world
pub fn begin() -> Instant {
    Instant::now()
}

/// The clock's seconds since `since` (real time times `PRW_TIME_SCALE`).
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

/// `2026-10-31T09:30:00Z` for `secs`.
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

/// Real milliseconds since 1970, never `PRW_NOW`: the check's steps are timed on the wall clock.
pub fn wall_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

/// `2026-10-31T09:30:00.123Z` for `ms`.
pub fn stamp_ms(ms: i64) -> String {
    let whole = stamp(ms.div_euclid(1000));
    format!("{}.{:03}Z", &whole[..19], ms.rem_euclid(1000))
}

/// The milliseconds of a stamp `stamp_ms` wrote (or `stamp`: whole seconds).
pub fn parse_ms(text: &str) -> Option<i64> {
    let (whole, fraction) = match text.len() {
        24 => (
            format!("{}Z", &text[..19]),
            text.get(20..23)?.parse::<i64>().ok()?,
        ),
        _ => (text.to_string(), 0),
    };
    Some(parse(&whole)? * 1000 + fraction)
}

/// `2026-10-31` for `secs`.
pub fn day(secs: i64) -> String {
    stamp(secs)[..10].to_string()
}

/// The seconds of `YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DD`, None for any other text.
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

/// A date of the calendar: month 1 to 12, day 1 to 31.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

impl Civil {
    /// The date of day number `days` since 1970 (Howard Hinnant's civil_from_days).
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

/// A time in local time as `now` sees it: "14:41" today, "yesterday 14:41" ("tomorrow 08:00"), "Sat 14:41" within a
/// week, then "26 Sept 14:41" (with the year when it is another).
pub fn when(secs: i64, now: i64) -> String {
    let (moment, today) = (secs + local_offset(secs), now + local_offset(now));
    let (day, then) = (moment.div_euclid(DAY), today.div_euclid(DAY));
    let at = clock_of(moment);
    match then - day {
        0 => at,
        1 => format!("yesterday {at}"),
        -1 => format!("tomorrow {at}"),
        far if far.abs() < 7 => format!("{} {at}", WEEKDAYS[(day + 3).rem_euclid(7) as usize]),
        _ => format!("{} {at}", dated(day, then)),
    }
}

/// The date of day number `day` as "26 Sept", with the year ("24 Dec 2025") when it is not the year of day `then`.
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
    format!("{number} {}{year}", MONTHS[month as usize - 1])
}

/// The heading of a day in local time as `now` sees it: "Today", "Yesterday", then the day in full, "Friday 25 Sept" (with
/// the year when it is another): what a log's days stand under.
pub fn day_name(secs: i64, now: i64) -> String {
    let (moment, today) = (secs + local_offset(secs), now + local_offset(now));
    let (day, then) = (moment.div_euclid(DAY), today.div_euclid(DAY));
    match then - day {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => format!(
            "{} {}",
            WEEKDAYS_LONG[(day + 3).rem_euclid(7) as usize],
            dated(day, then)
        ),
    }
}

/// A time in local time, always with its weekday, day and month: "Thu 19 Nov 14:02".
pub fn long(secs: i64) -> String {
    let moment = secs + local_offset(secs);
    let day = moment.div_euclid(DAY);
    let Civil {
        day: number, month, ..
    } = Civil::of_days(day);
    format!(
        "{} {number} {} {}",
        WEEKDAYS[(day + 3).rem_euclid(7) as usize],
        MONTHS[month as usize - 1],
        clock_of(moment)
    )
}

/// The time of day of a local moment, as `14:02`.
fn clock_of(moment: i64) -> String {
    let rest = moment.rem_euclid(DAY);
    format!("{:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

/// A span as every page says it: "42 s", "25 min", "3 h", "2 d", then whole weeks, never months. Rounded half up, never
/// "60 min", "24 h" or "7 d": those are "1 h", "1 d", "1 w".
pub fn span(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 60 {
        return format!("{secs} s");
    }
    for (size, unit, top) in [(60, "min", 60), (3600, "h", 24), (86400, "d", 7)] {
        let count = (secs as f64 / size as f64 + 0.5) as i64;
        if count < top {
            return format!("{count} {unit}");
        }
    }
    format!("{} w", (secs as f64 / 604_800.0 + 0.5) as i64)
}

/// How long a session has worked, as a ticking line says it: "40 s", "2 min 59 s", "1 h 05 min".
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
