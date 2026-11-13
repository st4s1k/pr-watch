//! The update's time rules, as plain functions of the time they are given: when the full look is due, and the window of
//! the automatic update's tries (once per release; a try that may pass by itself comes again after `RETRY`).
use prw_core::settings;

/// A look or a try that failed is tried again after this long at most.
pub const RETRY: i64 = 1_800;

/// The full look is due when `interval` seconds are on (0 is off) and the last look is older than that; one that
/// failed is due again after `RETRY` at most, since the look at the start often runs before the network is up.
pub fn due(interval: i64, checked_at: Option<i64>, failed: bool, now: i64) -> bool {
    if interval <= 0 {
        return false;
    }
    let Some(last) = checked_at else { return true };
    let every = if failed {
        interval.min(RETRY)
    } else {
        interval
    };
    now - last >= every
}

/// How often, in seconds, the quick look asks whether the release list changed.
pub const QUICK_EVERY: f64 = 300.0;
/// The Mac slept or PR Watch waited this many seconds since the last quick look: it looks again at once.
const QUICK_AFTER_SLEEP: i64 = 60;

/// The quick look is due when none ran yet, the last is `QUICK_EVERY` old (`since`, awake seconds), or the Mac slept or
/// PR Watch paused since it (`slept` seconds): the network and the list may have changed meanwhile. Off with the full
/// look (`interval` 0).
pub fn quick_due(interval: i64, since: Option<f64>, slept: i64) -> bool {
    interval > 0 && (since.is_none_or(|since| since >= QUICK_EVERY) || slept >= QUICK_AFTER_SLEEP)
}

/// What the automatic update does with a release now.
#[derive(Debug, PartialEq, Eq)]
pub enum Window {
    /// Try it.
    Open,
    /// Tried and answered: never again for this release.
    Spent,
    /// A try that may pass by itself failed: this many seconds to the next.
    Waits(i64),
}

/// The window for one release: `tried` it was answered, `retry_at` the last try that may pass by itself.
pub fn window(tried: bool, retry_at: Option<i64>, now: i64) -> Window {
    if tried {
        return Window::Spent;
    }
    match retry_at.map(|at| RETRY - (now - at)) {
        Some(left) if left > 0 => Window::Waits(left),
        _ => Window::Open,
    }
}

/// True outside the working hours at `now`: the automatic update sends no notification then.
pub fn after_hours(hours: Option<(u32, u32)>, now: i64) -> bool {
    !settings::within(hours, prw_core::clock::local_minutes(now))
}

#[cfg(test)]
#[path = "tests/time.rs"]
mod tests;
