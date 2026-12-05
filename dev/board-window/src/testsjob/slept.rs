use crate::watchdog::dark::{Dark, DARK_FILE};
use num_traits::ToPrimitive;
use std::fs;
use std::path::Path;

const DRIFT: f64 = 60.0;

pub struct Slept;

impl Slept {
    pub fn mac(state: &Path) -> f64 {
        let slept = Self::clocks();
        slept
            + Self::dark_now(
                Self::dark_of(&fs::read_to_string(state.join(DARK_FILE)).unwrap_or_default()),
                slept,
            )
    }

    pub fn clocks() -> f64 {
        #[cfg(target_os = "macos")]
        let (counts, skips) = (libc::CLOCK_MONOTONIC, libc::CLOCK_UPTIME_RAW);
        #[cfg(not(target_os = "macos"))]
        let (counts, skips) = (libc::CLOCK_BOOTTIME, libc::CLOCK_MONOTONIC);
        (Self::clock(counts) - Self::clock(skips)).trunc().max(0.0)
    }

    pub fn dark_of(text: &str) -> Option<(f64, f64)> {
        let float = |n: i64| n.to_f64().unwrap_or_default();
        Dark::of(text).map(|note| (float(note.slept), float(note.dark)))
    }

    pub fn dark_now(note: Option<(f64, f64)>, slept: f64) -> f64 {
        note.filter(|(noted, _)| *noted <= slept + DRIFT)
            .map_or(0.0, |(_, dark)| dark)
    }

    fn clock(id: libc::clockid_t) -> f64 {
        let mut at = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        unsafe { libc::clock_gettime(id, &raw mut at) };
        at.tv_sec.to_f64().unwrap_or_default() + at.tv_nsec.to_f64().unwrap_or_default() / 1e9
    }
}

#[cfg(test)]
#[path = "tests/slept.rs"]
mod tests;
