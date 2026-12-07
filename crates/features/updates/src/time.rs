use prw_types::settings;

pub const RETRY: i64 = 1_800;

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

pub const QUICK_EVERY: f64 = 300.0;
const QUICK_AFTER_SLEEP: i64 = 60;

pub fn quick_due(interval: i64, since: Option<f64>, slept: i64) -> bool {
    interval > 0 && (since.is_none_or(|since| since >= QUICK_EVERY) || slept >= QUICK_AFTER_SLEEP)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Window {
    Open,
    Spent,
    Waits(i64),
}

pub fn window(tried: bool, retry_at: Option<i64>, now: i64) -> Window {
    if tried {
        return Window::Spent;
    }
    match retry_at.map(|at| RETRY - (now - at)) {
        Some(left) if left > 0 => Window::Waits(left),
        _ => Window::Open,
    }
}

pub fn after_hours(hours: Option<(u32, u32)>, now: i64) -> bool {
    !settings::within(hours, prw_types::clock::local_minutes(now))
}

#[cfg(test)]
#[path = "tests/time.rs"]
mod tests;
