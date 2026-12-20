use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use crate::awakeclock::AwakeClock;
use crate::clock;
use crate::safefile::SafeFile;

const SLEEP_GAP: i64 = 30;
const FORGET: i64 = clock::DAY;

#[derive(Default)]
struct Spans {
    last: Option<(i64, Duration)>,
    paused_from: Option<i64>,
    done: Vec<(i64, i64)>,
    file: Option<PathBuf>,
    loaded: bool,
}

static SPANS: Mutex<Spans> = Mutex::new(Spans {
    last: None,
    paused_from: None,
    done: Vec::new(),
    file: None,
    loaded: false,
});

fn ensure_loaded(spans: &mut Spans, now: i64) {
    if spans.loaded {
        return;
    }
    spans.loaded = true;
    let Some(path) = spans.file.as_ref() else {
        return;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let Ok(saved) = serde_json::from_str::<Vec<(i64, i64)>>(&text) else {
        return;
    };
    spans
        .done
        .extend(saved.into_iter().filter(|(_, end)| now - end < FORGET));
}

fn save(spans: &Spans) {
    let Some(path) = spans.file.as_ref() else {
        return;
    };
    if let Ok(bytes) = serde_json::to_vec(&spans.done) {
        let _ = SafeFile::write(path, &bytes);
    }
}

pub fn use_file(path: PathBuf) {
    let Ok(mut spans) = SPANS.lock() else { return };
    spans.file = Some(path);
    spans.loaded = false;
}

pub fn drop_memory() {
    let Ok(mut spans) = SPANS.lock() else { return };
    spans.last = None;
    spans.paused_from = None;
    spans.done.clear();
    spans.loaded = false;
}

pub fn tick() {
    tick_at(clock::now(), AwakeClock::now());
}

pub fn tick_at(wall: i64, awake: Duration) {
    let Ok(mut spans) = SPANS.lock() else { return };
    ensure_loaded(&mut spans, wall);
    let mut changed = false;
    if let Some((was, at)) = spans.last {
        let elapsed = i64::try_from(awake.saturating_sub(at).as_secs()).unwrap_or(0);
        let slept = wall - was - elapsed;
        if slept > SLEEP_GAP {
            spans.done.push((wall - slept, wall));
            changed = true;
        }
    }
    spans.last = Some((wall, awake));
    let before = spans.done.len();
    spans.done.retain(|(_, end)| wall - end < FORGET);
    if changed || spans.done.len() != before {
        save(&spans);
    }
}

pub fn reset() {
    let Ok(mut spans) = SPANS.lock() else { return };
    if let Some(path) = spans.file.take() {
        let _ = fs::remove_file(path);
    }
    *spans = Spans::default();
}

pub fn paused(on: bool, now: i64) {
    let Ok(mut spans) = SPANS.lock() else { return };
    ensure_loaded(&mut spans, now);
    match (on, spans.paused_from) {
        (true, None) => spans.paused_from = Some(now),
        (false, Some(from)) => {
            spans.done.push((from, now));
            spans.paused_from = None;
            spans.done.retain(|(_, end)| now - end < FORGET);
            save(&spans);
        }
        _ => {}
    }
}

pub fn since(from: i64, now: i64) -> i64 {
    let Ok(mut spans) = SPANS.lock() else {
        return 0;
    };
    ensure_loaded(&mut spans, now);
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
