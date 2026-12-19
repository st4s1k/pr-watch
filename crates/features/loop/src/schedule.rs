use num_traits::ToPrimitive;
use prw_core::config::Settings;
use prw_types::settings;
use prw_types::statedir::StateDir;

const INTERVAL: u64 = 60;
const AFTER_HOURS: u64 = 3600;
const LEAST_INTERVAL: u64 = 30;
const LEAST_AFTER_HOURS: u64 = 60;
pub const PAUSED_EVERY: f64 = 30.0;

#[derive(Debug, PartialEq, Eq)]
pub struct Timing {
    interval: u64,
    after_hours: u64,
    hours: Option<(u32, u32)>,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Mode {
    Manual,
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

    pub fn interval(&self) -> u64 {
        self.interval
    }

    pub fn after_hours(&self) -> u64 {
        self.after_hours
    }

    pub fn hours_from(&self) -> Option<String> {
        self.hours
            .map(|(from, _)| format!("{:02}:{:02}", from / 60, from % 60))
    }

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

    pub fn manual(&self, minutes: u32) -> bool {
        self.mode(minutes) == Mode::Manual
    }

    pub fn secs(&self, minutes: u32) -> u64 {
        match self.mode(minutes) {
            Mode::Manual => 0,
            Mode::Every(secs) => secs,
        }
    }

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

pub fn due(mode: Mode, since: Option<f64>, asked: bool, paused: bool) -> bool {
    if asked {
        return true;
    }
    match mode {
        Mode::Manual => false,
        Mode::Every(secs) => {
            let wait = if paused {
                PAUSED_EVERY.min(secs.to_f64().unwrap_or_default())
            } else {
                secs.to_f64().unwrap_or_default()
            };
            since.is_none_or(|since| since >= wait)
        }
    }
}

pub fn starts_on_power_on(mode: Mode) -> bool {
    mode != Mode::Manual
}

#[cfg(test)]
#[path = "tests/schedule.rs"]
mod tests;
