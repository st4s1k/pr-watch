use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use regex::Regex;
use std::sync::LazyLock;

static STAMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\|([0-9]{10})\b").expect("a fixed pattern"));
static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\bresets?\s+(?:at\s+)?([0-9]{1,2})(?::([0-9]{2}))?\s*(am|pm)?(?:\s*\(([^)]+)\))?",
    )
    .expect("a fixed pattern")
});

#[derive(Clone, Debug, PartialEq)]
pub struct Reset {
    pub at: Timestamp,
    pub zone: String,
}

impl Reset {
    fn zone_of(name: &str) -> Option<TimeZone> {
        if name.is_empty() {
            Some(TimeZone::system())
        } else {
            TimeZone::get(name).ok()
        }
    }

    fn next_at(now: Timestamp, hour: i8, minute: i8, zone: &str) -> Option<Timestamp> {
        let tz = Self::zone_of(zone)?;
        let here = now.to_zoned(tz.clone());
        let today = here.date().at(hour, minute, 0, 0);
        let target = if today <= here.datetime() {
            today.checked_add(1.day()).ok()?
        } else {
            today
        };
        Some(target.to_zoned(tz).ok()?.timestamp())
    }

    pub fn of(line: &str, now: Timestamp) -> Option<Reset> {
        if let Some(stamp) = STAMP.captures(line) {
            return Some(Reset {
                at: Timestamp::from_second(stamp[1].parse().ok()?).ok()?,
                zone: String::new(),
            });
        }
        let m = CLOCK.captures(line)?;
        let (minutes, half) = (m.get(2), m.get(3).map(|h| h.as_str().to_lowercase()));
        if minutes.is_none() && half.is_none() {
            return None;
        }
        let hour: i8 = m[1].parse().ok()?;
        let minute: i8 = minutes.map_or(Some(0), |x| x.as_str().parse().ok())?;
        let zone = m.get(4).map_or("", |z| z.as_str().trim());
        let wrong_hour = if half.is_some() {
            !(1..=12).contains(&hour)
        } else {
            hour > 23
        };
        if minute > 59 || wrong_hour {
            return None;
        }
        let h = match half.as_deref() {
            Some(half) => hour % 12 + if half == "pm" { 12 } else { 0 },
            None => hour,
        };
        Some(Reset {
            at: Self::next_at(now, h, minute, zone)?,
            zone: zone.to_string(),
        })
    }

    pub fn clock(&self, at: Timestamp) -> String {
        at.to_zoned(Self::zone_of(&self.zone).unwrap_or(TimeZone::UTC))
            .strftime("%H:%M")
            .to_string()
    }
}
