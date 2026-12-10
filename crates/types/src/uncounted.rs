use std::sync::Mutex;
use std::time::Instant;

use crate::clock;

const SLEEP_GAP: i64 = 30;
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

pub fn reset() {
    let Ok(mut spans) = SPANS.lock() else { return };
    *spans = Spans::default();
}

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

pub fn since(from: i64, now: i64) -> i64 {
    let Ok(spans) = SPANS.lock() else { return 0 };
    let open = spans.paused_from.map(|began| (began, now));
    covered(spans.done.iter().copied().chain(open), from, now)
}

pub fn awake(from: i64, now: i64) -> i64 {
    now - from - since(from, now)
}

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
#[path = "tests/uncounted.rs"]
mod tests;
