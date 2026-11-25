// The seconds this Mac slept, from its two clocks, plus the dark wake the watchdog noted (state/.mac-dark, which
// watchdog/dark.rs holds and sleep.rs writes): a run the Mac slept through does not count (suite.rs). Twin of `macSlept` in
// runner/ts/world.mjs, which is gone.
use crate::watchdog::dark::{Dark, DARK_FILE};
use std::fs;
use std::path::Path;

const DRIFT: f64 = 60.0; // a reading up to 1 min lower is the clock's drift, not a new start of the Mac

/// How long this Mac has slept since it started
pub struct Slept;

impl Slept {
    /// Seconds this Mac has slept since it started: the clocks' sleep plus the dark wake the watchdog noted in `state`
    pub fn mac(state: &Path) -> f64 {
        let slept = Self::clocks();
        slept
            + Self::dark_now(
                Self::dark_of(&fs::read_to_string(state.join(DARK_FILE)).unwrap_or_default()),
                slept,
            )
    }

    /// Whole seconds this Mac's clocks slept since it started: the clock that counts sleep less the one that does not. Linux has no
    /// CLOCK_UPTIME_RAW: its CLOCK_BOOTTIME counts sleep and CLOCK_MONOTONIC does not (the Mac's two, the other way). Both count dark
    /// wake as awake
    pub fn clocks() -> f64 {
        #[cfg(target_os = "macos")]
        let (counts, skips) = (libc::CLOCK_MONOTONIC, libc::CLOCK_UPTIME_RAW);
        #[cfg(not(target_os = "macos"))]
        let (counts, skips) = (libc::CLOCK_BOOTTIME, libc::CLOCK_MONOTONIC);
        (Self::clock(counts) - Self::clock(skips)).trunc().max(0.0)
    }

    /// The watchdog's note in state/.mac-dark, "<seconds since 1970> <seconds the clocks slept> <seconds of dark wake>": the last
    /// two; none when the text is no note
    pub fn dark_of(text: &str) -> Option<(f64, f64)> {
        Dark::of(text).map(|note| (note.slept as f64, note.dark as f64))
    }

    /// The dark wake noted, when the note is of this start of the Mac (its clocks slept no more than now); else none
    pub fn dark_now(note: Option<(f64, f64)>, slept: f64) -> f64 {
        note.filter(|(noted, _)| *noted <= slept + DRIFT)
            .map_or(0.0, |(_, dark)| dark)
    }

    fn clock(id: libc::clockid_t) -> f64 {
        let mut at = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: the clock's time written into `at`, which lives through the call
        unsafe { libc::clock_gettime(id, &mut at) };
        at.tv_sec as f64 + at.tv_nsec as f64 / 1e9
    }
}

#[cfg(test)]
#[path = "tests/slept.rs"]
mod tests;
