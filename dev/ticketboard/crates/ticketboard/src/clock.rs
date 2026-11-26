use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, FixedOffset, Local, Offset, TimeZone};

pub const DAY: i64 = 86_400;

pub fn local_offset(secs: i64) -> i64 {
    Local
        .timestamp_opt(secs, 0)
        .single()
        .map_or(0, |at| i64::from(at.offset().fix().local_minus_utc()))
}

pub fn local_minutes(secs: i64) -> u32 {
    let local = (secs + local_offset(secs)).rem_euclid(DAY);
    u32::try_from(local / 60).unwrap_or(0) % (24 * 60)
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

fn moment(text: &str) -> Option<DateTime<FixedOffset>> {
    let text = text.trim();
    let plain = match (text.find('.'), text.rfind(['+', '-'])) {
        (Some(dot), Some(zone)) if zone > dot => format!("{}{}", &text[..dot], &text[zone..]),
        _ => text.to_string(),
    };
    DateTime::parse_from_str(&plain, "%Y-%m-%dT%H:%M:%S%z")
        .or_else(|_| DateTime::parse_from_rfc2822(text))
        .ok()
}

pub fn jira_time(text: &str) -> Option<i64> {
    moment(text).map(|when| when.timestamp())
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

    pub fn days(self) -> i64 {
        let year = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        };
        let era = year.div_euclid(400);
        let yoe = year.rem_euclid(400);
        let month = if self.month > 2 {
            self.month - 3
        } else {
            self.month + 9
        };
        let doy = (153 * month + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }
}

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
