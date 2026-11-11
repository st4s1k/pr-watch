//! Time that does not count toward a review's time limit: the Mac asleep, PR Watch paused. `prw serve` ticks this
//! every few seconds and tells when a pause begins and ends; a tick that finds more wall time passed than the
//! awake clock saw means the Mac slept. Kept in memory: a restart forgets the spans, which only lets a pass that
//! was running through one run out sooner, as the limit always did.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::sync::Mutex;
use std::time::Instant;

use crate::clock;

/// More wall seconds than awake seconds between two ticks by this much is a sleep, not a slow tick.
const SLEEP_GAP: i64 = 30;
/// Spans that ended this long ago are forgotten: no pass runs a day.
const FORGET: i64 = clock::DAY;

#[derive(Default)]
struct Spans {
    last: Option<(i64, Instant)>,
    paused_from: Option<i64>,
    done: Vec<(i64, i64)>,
}

static SPANS: Mutex<Spans> = Mutex::new(Spans {
    last: None,
    paused_from: None,
    done: Vec::new(),
});

/// One look at the clocks: a gap between the wall and the awake clock is a sleep that just ended.
pub fn tick() {
    let (wall, awake) = (clock::now(), Instant::now());
    let Ok(mut spans) = SPANS.lock() else { return };
    if let Some((was, at)) = spans.last {
        let slept = wall - was - i64::try_from(awake.duration_since(at).as_secs()).unwrap_or(0);
        if slept > SLEEP_GAP {
            spans.done.push((wall - slept, wall));
        }
    }
    spans.last = Some((wall, awake));
    spans.done.retain(|(_, end)| wall - end < FORGET);
}

/// PR Watch pauses (`true`) or goes on (`false`) at `now`.
pub fn paused(on: bool, now: i64) {
    let Ok(mut spans) = SPANS.lock() else { return };
    match (on, spans.paused_from) {
        (true, None) => spans.paused_from = Some(now),
        (false, Some(from)) => {
            spans.done.push((from, now));
            spans.paused_from = None;
        }
        _ => {}
    }
}

/// The seconds between `from` and `now` that do not count: asleep or paused.
pub fn since(from: i64, now: i64) -> i64 {
    let Ok(spans) = SPANS.lock() else { return 0 };
    let open = spans.paused_from.map(|began| (began, now));
    covered(spans.done.iter().copied().chain(open), from, now)
}

/// The seconds between `from` and `now` that do count: awake and not paused. A limit that counts awake time ends a
/// wait by this, not by the wall clock: a Mac that slept through a limit does not run out of time.
pub fn awake(from: i64, now: i64) -> i64 {
    now - from - since(from, now)
}

/// The seconds of `from..now` that `spans` cover, each second once.
fn covered(spans: impl Iterator<Item = (i64, i64)>, from: i64, now: i64) -> i64 {
    let mut inside: Vec<(i64, i64)> = spans
        .map(|(a, b)| (a.max(from), b.min(now)))
        .filter(|(a, b)| a < b)
        .collect();
    inside.sort_unstable();
    let mut total = 0;
    let mut reached = from;
    for (a, b) in inside {
        let a = a.max(reached);
        if b > a {
            total += b - a;
            reached = b;
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::covered;

    #[test]
    fn a_span_counts_only_where_the_pass_ran() {
        let spans = [(0, 50), (90, 200)];
        assert_eq!(covered(spans.into_iter(), 40, 100), 10 + 10);
        assert_eq!(covered(spans.into_iter(), 60, 80), 0);
    }

    #[test]
    fn a_sleep_inside_a_pause_counts_once() {
        let spans = [(100, 400), (200, 300), (350, 500)];
        assert_eq!(covered(spans.into_iter(), 0, 1000), 400);
    }
}
