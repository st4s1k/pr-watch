// A time said as pr-watch says it (it was devboard/hooks/reader/clock.ts when): 14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41.
// One helper for every card that says a time: `said` for a time gone, `back` for a wait still ahead.
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

/// The words for a time, as the cards say it
pub struct When;

impl When {
    /// `at` as the words for a time seen at `now`, in `now`'s time zone (this Mac's)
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
            _ => format!("{} {} {hm}", at.day(), MONTHS[at.month() as usize - 1]),
        }
    }

    /// When a wait that ends at `until` (seconds since 1970) ends, seen at `now` in `zone`, as the foot says it and the hover:
    /// a time of today's date follows `at` ("at 18:41"); a time of another date has its date instead ("Fri 6 Nov 18:41"), as a
    /// wait can be the week's and a bare 18:41 reads as today's. None once it is gone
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

    /// The same words for the moment `end`, gone or not (a runner's log line names a wait's end either way)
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
