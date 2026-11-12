//! What the header's Auto review switch and the interval picker read of Settings (`autoReview` of /api/status): the
//! switch, the limits, today's count and the working hours with the words for them.
use prw_core::statedir::StateDir;

use serde_json::{json, Value};

use crate::file::{hours_of, hours_on, read_raw};
use crate::pattern;
use crate::switches::hours_words;

const FROM: &str = "08:00";
const TO: &str = "19:00";

fn minutes_of(time: &str) -> u32 {
    time.split_once(':').map_or(0, |(hour, minute)| {
        hour.parse::<u32>().unwrap_or(0) * 60 + minute.parse::<u32>().unwrap_or(0)
    })
}

/// The hours in words, as the picker's hover says them: "always", "all day", "active now" or when they start.
fn text(on: bool, (from, to): (&str, &str), active: bool, minutes: u32) -> String {
    if !on {
        "always".into()
    } else if from == to {
        "all day".into()
    } else if active {
        "active now".into()
    } else {
        let tomorrow = if minutes >= minutes_of(from) {
            "tomorrow "
        } else {
            ""
        };
        format!("waits until {tomorrow}{from}")
    }
}

/// `autoReview`: the switch, the limits, `today` (reviews started today), and the working hours at `minutes` of the
/// local day, with `after_every` seconds between checks outside them.
pub fn auto_review(state_dir: &StateDir, today: u32, minutes: u32, after_every: u64) -> Value {
    let raw = read_raw(state_dir).ok().flatten().unwrap_or_default();
    let own = &raw["auto_review"];
    let saved = hours_of(&raw);
    let end = |key: &str, default: &str| {
        saved[key]
            .as_str()
            .and_then(pattern::hhmm)
            .unwrap_or_else(|| default.into())
    };
    let (from, to, on) = (end("from", FROM), end("to", TO), hours_on(&raw));
    let (window, active) = hours_words(&raw, minutes);
    json!({
        "enabled": own["on"].as_bool().unwrap_or(true), "maxLines": own["max_lines"], "maxPerDay": own["max_per_day"],
        "today": today,
        "hours": {"on": on, "window": window, "active": active, "text": text(on, (&from, &to), active, minutes),
            "from": from, "to": to, "afterEvery": after_every},
    })
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn the_hours_say_when_they_start() {
        assert_eq!(text(false, ("08:00", "19:00"), true, 0), "always");
        assert_eq!(text(true, ("08:00", "08:00"), true, 0), "all day");
        assert_eq!(text(true, ("08:00", "19:00"), true, 600), "active now");
        assert_eq!(
            text(true, ("08:00", "19:00"), false, 300),
            "waits until 08:00"
        );
        assert_eq!(
            text(true, ("08:00", "19:00"), false, 1200),
            "waits until tomorrow 08:00"
        );
    }
}
