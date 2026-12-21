use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone};

pub const DAY: i64 = 86_400;
const STAMP: &str = "%Y-%m-%dT%H:%M:%SZ";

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
    let at = DateTime::from_timestamp(secs, 0).unwrap_or_default();
    at.format(STAMP).to_string()
}

pub fn wall_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

pub fn parse(text: &str) -> Option<i64> {
    let at = match text.len() {
        10 => NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .ok()?
            .and_time(NaiveTime::MIN),
        20 => NaiveDateTime::parse_from_str(text, STAMP).ok()?,
        _ => return None,
    };
    let secs = at.and_utc().timestamp();
    stamp(secs).starts_with(text).then_some(secs)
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

#[cfg(test)]
#[path = "tests/clock.rs"]
mod tests;
