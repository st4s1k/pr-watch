use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

pub struct When;

impl When {
    pub fn said(at: Timestamp, now: &Zoned) -> String {
        let at = at.to_zoned(now.time_zone().clone());
        let days = now
            .date()
            .since(at.date())
            .map_or(0, |span| span.get_days());
        let hm = at.strftime("%H:%M");
        match days {
            0 => hm.to_string(),
            1 => format!("yesterday {hm}"),
            d if d < 7 => format!("{} {hm}", at.strftime("%a")),
            _ => {
                let month = usize::from(at.month().unsigned_abs());
                format!("{} {} {hm}", at.day(), MONTHS[month - 1])
            }
        }
    }

    pub fn day(said: &str) -> &str {
        match said.rsplit_once(' ') {
            Some((day, clock)) if Self::is_clock(clock) => day,
            _ => said,
        }
    }

    fn is_clock(word: &str) -> bool {
        jiff::civil::Time::strptime("%H:%M", word).is_ok()
    }

    pub fn day_and_hm(at: Timestamp, now: &Zoned) -> String {
        let at = at.to_zoned(now.time_zone().clone());
        let today = at.date() == now.date();
        at.strftime(if today { "%H:%M" } else { "%m-%d %H:%M" })
            .to_string()
    }

    pub fn back(until: i64, now: Timestamp, zone: &TimeZone, at: &str) -> Option<String> {
        if until <= now.as_second() {
            return None;
        }
        Some(Self::ends(
            Timestamp::from_second(until).ok()?,
            now,
            zone,
            at,
        ))
    }

    pub fn ends(end: Timestamp, now: Timestamp, zone: &TimeZone, at: &str) -> String {
        let end = end.to_zoned(zone.clone());
        let time = end.strftime("%H:%M");
        if end.date() == now.to_zoned(zone.clone()).date() {
            format!("{at}{time}")
        } else {
            format!("{} {time}", end.strftime("%a %-d %b"))
        }
    }
}

#[cfg(test)]
#[path = "tests/when.rs"]
mod tests;
