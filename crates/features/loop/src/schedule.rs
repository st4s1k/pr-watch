use num_traits::ToPrimitive;
use prw_core::config::Settings;
use prw_types::statedir::StateDir;
use prw_types::{clock, settings, uncounted};

pub const PAUSED_EVERY: f64 = 30.0;

const LEAST_STOPPED_SECS: i64 = 30 * 60;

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

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Round {
    Look,
    Check,
}

impl Round {
    pub fn next(mode: Mode, asked: bool, paused: bool) -> Round {
        if mode == Mode::Manual && paused && !asked {
            Round::Look
        } else {
            Round::Check
        }
    }
}

impl Timing {
    pub fn read(state_dir: &StateDir) -> Timing {
        let settings = Settings::of(state_dir);
        Timing {
            interval: settings.check_interval(),
            after_hours: settings.after_hours_interval(),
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

    pub fn checks_stopped_after(&self, end: i64, now: i64) -> Option<i64> {
        let every = |at| self.secs(clock::local_minutes(at));
        let longest = i64::try_from(every(end).max(every(now))).unwrap_or(i64::MAX);
        let allowed = longest.saturating_mul(2).max(LEAST_STOPPED_SECS);
        (uncounted::awake(end, now) > allowed).then_some(allowed)
    }
}

pub fn due(mode: Mode, since: Option<f64>, asked: bool, paused: bool) -> bool {
    if asked {
        return true;
    }
    let every = match mode {
        Mode::Manual => None,
        Mode::Every(secs) => Some(secs.to_f64().unwrap_or_default()),
    };
    let wait = if paused {
        Some(every.map_or(PAUSED_EVERY, |every| every.min(PAUSED_EVERY)))
    } else {
        every
    };
    wait.is_some_and(|wait| since.is_none_or(|since| since >= wait))
}

pub fn starts_on_power_on(mode: Mode) -> bool {
    mode != Mode::Manual
}

#[cfg(test)]
#[path = "tests/schedule.rs"]
mod tests;
