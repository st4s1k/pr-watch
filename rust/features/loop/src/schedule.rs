//! The time math of the loop: which interval holds now (inside the working hours, outside them, or Manual), whether
//! the hours hold at a local time, and whether a check is due.
use std::path::Path;

use prw_core::settings;

const INTERVAL: u64 = 60;
const AFTER_HOURS: u64 = 3600;
const LEAST_INTERVAL: u64 = 30;
const LEAST_AFTER_HOURS: u64 = 60;
/// While GitHub cannot be reached, it is looked at this often (seconds of the clock).
pub const PAUSED_EVERY: f64 = 30.0;

/// What the settings say about when to check.
#[derive(Debug, PartialEq, Eq)]
pub struct Timing {
    interval: u64,
    after_hours: u64,
    /// The working hours as minutes of the day, `from` and `to`; None: always working.
    hours: Option<(u32, u32)>,
}

/// How checks follow each other now.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    /// Only Check now checks.
    Manual,
    /// A check this many seconds after the last one ended.
    Every(u64),
}

impl Timing {
    pub fn read(state_dir: &Path) -> Timing {
        let number = |key: &str, default: u64| {
            settings::setting(state_dir, key)
                .as_u64()
                .unwrap_or(default)
        };
        let least = |secs: u64, least: u64| if secs == 0 { 0 } else { secs.max(least) };
        Timing {
            interval: least(number("check_interval", INTERVAL), LEAST_INTERVAL),
            after_hours: least(
                number("after_hours_interval", AFTER_HOURS),
                LEAST_AFTER_HOURS,
            ),
            hours: hours(&settings::setting(state_dir, "working_hours")),
        }
    }

    /// True inside the working hours at `minutes` since local midnight.
    pub fn working(&self, minutes: u32) -> bool {
        match self.hours {
            None => true,
            Some((from, to)) if from == to => true,
            Some((from, to)) if from < to => (from..to).contains(&minutes),
            Some((from, to)) => minutes >= from || minutes < to,
        }
    }

    pub fn mode(&self, minutes: u32) -> Mode {
        let secs = if self.working(minutes) {
            self.interval
        } else {
            self.after_hours
        };
        if secs == 0 {
            Mode::Manual
        } else {
            Mode::Every(secs)
        }
    }

    /// The mode in words: `manual`, `every 1 min`, `after hours · every 1 h`.
    pub fn words(&self, minutes: u32) -> String {
        let after = if self.working(minutes) {
            ""
        } else {
            "after hours · "
        };
        match self.mode(minutes) {
            Mode::Manual if after.is_empty() => "manual".into(),
            Mode::Manual => "after hours · manual".into(),
            Mode::Every(secs) => format!("{after}every {}", span(secs)),
        }
    }
}

fn span(secs: u64) -> String {
    match secs {
        s if s % 3600 == 0 => format!("{} h", s / 3600),
        s if s % 60 == 0 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

/// `working_hours` as minutes of the day. Off (`on` false) is always working; hours with no `on` are on.
fn hours(setting: &serde_json::Value) -> Option<(u32, u32)> {
    let on = setting["on"]
        .as_bool()
        .unwrap_or(setting["from"].is_string());
    let minutes = |key: &str| {
        let (hour, minute) = setting[key].as_str()?.split_once(':')?;
        Some(hour.parse::<u32>().ok()? * 60 + minute.parse::<u32>().ok()?)
    };
    on.then(|| Some((minutes("from")?, minutes("to")?)))?
}

/// Is a check due? `since` is the clock's seconds since the last one ended (None: none yet). A press of Check now is
/// always due; Manual never is by itself; a pause looks again sooner than the interval.
pub fn due(mode: Mode, since: Option<f64>, asked: bool, paused: bool) -> bool {
    if asked {
        return true;
    }
    match mode {
        Mode::Manual => false,
        Mode::Every(secs) => {
            let wait = if paused {
                PAUSED_EVERY.min(secs as f64)
            } else {
                secs as f64
            };
            since.is_none_or(|since| since >= wait)
        }
    }
}

/// Power on starts a check at once, also outside the hours; Manual starts none.
pub fn starts_on_power_on(mode: Mode) -> bool {
    mode != Mode::Manual
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NINE: u32 = 9 * 60;
    const TEN_PM: u32 = 22 * 60;

    fn timing(interval: u64, after_hours: u64, hours: serde_json::Value) -> Timing {
        Timing {
            interval,
            after_hours,
            hours: super::hours(&hours),
        }
    }

    #[test]
    fn the_hours_hold_in_local_time() {
        let day = timing(
            60,
            3600,
            json!({"on": true, "from": "08:00", "to": "19:00"}),
        );
        assert!(day.working(NINE) && !day.working(TEN_PM));
        assert!(!day.working(7 * 60 + 59) && day.working(8 * 60) && !day.working(19 * 60));
        let night = timing(
            60,
            3600,
            json!({"on": true, "from": "22:00", "to": "06:00"}),
        );
        assert!(night.working(23 * 60) && night.working(5 * 60) && !night.working(NINE));
        let all_day = timing(
            60,
            3600,
            json!({"on": true, "from": "08:00", "to": "08:00"}),
        );
        assert!(all_day.working(3 * 60));
        let off = timing(
            60,
            3600,
            json!({"on": false, "from": "08:00", "to": "19:00"}),
        );
        assert!(off.working(TEN_PM), "off: always working");
        let old = timing(60, 3600, json!({"from": "08:00", "to": "19:00"}));
        assert!(!old.working(TEN_PM), "hours with no on have them on");
    }

    #[test]
    fn the_interval_follows_the_hours() {
        let t = timing(
            60,
            3600,
            json!({"on": true, "from": "08:00", "to": "19:00"}),
        );
        assert_eq!(t.mode(NINE), Mode::Every(60));
        assert_eq!(t.mode(TEN_PM), Mode::Every(3600));
        assert_eq!(t.words(TEN_PM), "after hours · every 1 h");
        assert_eq!(t.words(NINE), "every 1 min");
        let manual = timing(0, 0, json!({"on": true, "from": "08:00", "to": "19:00"}));
        assert_eq!(
            (manual.mode(NINE), manual.mode(TEN_PM)),
            (Mode::Manual, Mode::Manual)
        );
        assert_eq!(manual.words(NINE), "manual");
    }

    #[test]
    fn power_on_checks_at_once_but_not_in_manual() {
        assert!(starts_on_power_on(Mode::Every(3600)));
        assert!(!starts_on_power_on(Mode::Manual));
    }

    #[test]
    fn a_check_is_due_after_the_interval_from_the_last_end() {
        let every = Mode::Every(60);
        assert!(due(every, None, false, false), "none yet: at once");
        assert!(!due(every, Some(59.0), false, false));
        assert!(due(every, Some(60.0), false, false));
        assert!(
            !due(Mode::Manual, None, false, false),
            "Manual: not by itself"
        );
        assert!(
            due(Mode::Manual, Some(1.0), true, false),
            "Check now, also in Manual"
        );
        assert!(
            due(every, Some(30.0), false, true),
            "a pause looks again sooner"
        );
    }
}
