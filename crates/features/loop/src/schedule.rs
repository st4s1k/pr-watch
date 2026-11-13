//! The time math of the loop: which interval holds now (inside the working hours, outside them, or Manual), whether
//! the hours hold at a local time, and whether a check is due.

use prw_core::config::Settings;
use prw_core::settings;
use prw_core::statedir::StateDir;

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
    pub fn read(state_dir: &StateDir) -> Timing {
        let settings = Settings::of(state_dir);
        let number = |key: &str, default: u64| settings.setting(key).as_u64().unwrap_or(default);
        let least = |secs: u64, least: u64| if secs == 0 { 0 } else { secs.max(least) };
        Timing {
            interval: least(number("check_interval", INTERVAL), LEAST_INTERVAL),
            after_hours: least(
                number("after_hours_interval", AFTER_HOURS),
                LEAST_AFTER_HOURS,
            ),
            hours: settings.working_hours(),
        }
    }

    /// Seconds between checks inside the working hours; 0 is Manual.
    pub fn interval(&self) -> u64 {
        self.interval
    }

    /// Seconds between checks outside them; 0 is Manual.
    pub fn after_hours(&self) -> u64 {
        self.after_hours
    }

    /// The working hours as the time of day they start, `HH:MM`; None: always working.
    pub fn hours_from(&self) -> Option<String> {
        self.hours
            .map(|(from, _)| format!("{:02}:{:02}", from / 60, from % 60))
    }

    /// True inside the working hours at `minutes` since local midnight.
    pub fn working(&self, minutes: u32) -> bool {
        settings::within(self.hours, minutes)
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
#[path = "tests/schedule.rs"]
mod tests;
