use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::awakeclock::AwakeClock;
use crate::clock;
use crate::safefile::SafeFile;

const SLEEP_GAP: i64 = 30;
const SAVE_EVERY: i64 = 60;
const OFF_GAP: i64 = SAVE_EVERY + SLEEP_GAP;
const FORGET: i64 = clock::DAY;

#[derive(Default)]
struct Spans {
    last: Option<(i64, Duration)>,
    paused_from: Option<i64>,
    done: Vec<(i64, i64)>,
    kept_in: Option<PathBuf>,
    saved_at: Option<i64>,
}

static SPANS: Mutex<Spans> = Mutex::new(Spans {
    last: None,
    paused_from: None,
    done: Vec::new(),
    kept_in: None,
    saved_at: None,
});

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    last_look: Option<i64>,
    spans: Vec<(i64, i64)>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OnDisk {
    Saved(Saved),
    SpansOnly(Vec<(i64, i64)>),
}

impl Saved {
    fn read(path: &Path) -> io::Result<Self> {
        let text = match fs::read_to_string(path) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            read => read?,
        };
        Ok(match serde_json::from_str(&text)? {
            OnDisk::Saved(saved) => saved,
            OnDisk::SpansOnly(spans) => Self {
                last_look: None,
                spans,
            },
        })
    }

    fn unread(path: &Path) -> Self {
        let written = fs::metadata(path).and_then(|file| file.modified());
        Self {
            last_look: written.ok().map(clock::secs),
            spans: Vec::new(),
        }
    }

    fn spans_at(self, now: i64) -> Vec<(i64, i64)> {
        let off = self
            .last_look
            .filter(|last| now - last > OFF_GAP)
            .map(|last| (last, now));
        known_at(self.spans.into_iter().chain(off), now)
    }
}

fn known_at(spans: impl IntoIterator<Item = (i64, i64)>, now: i64) -> Vec<(i64, i64)> {
    spans
        .into_iter()
        .map(|(from, end)| (from, end.min(now)))
        .filter(|(from, end)| from < end && now - end < FORGET)
        .collect()
}

impl Spans {
    fn opened(path: &Path) -> (Self, io::Result<()>) {
        let now = clock::now();
        let (saved, read) = match Saved::read(path) {
            Ok(saved) => (saved, Ok(())),
            Err(why) => (Saved::unread(path), Err(why)),
        };
        let opened = Self {
            last: Some((now, AwakeClock::now())),
            done: saved.spans_at(now),
            ..Self::default()
        };
        (opened, read)
    }

    fn forget(&mut self, now: i64) {
        self.done = known_at(std::mem::take(&mut self.done), now);
    }

    fn save(&mut self, now: i64) {
        let Some(path) = self.kept_in.as_ref() else {
            return;
        };
        let saved = Saved {
            last_look: Some(now),
            spans: self.done.clone(),
        };
        match serde_json::to_vec(&saved) {
            Ok(bytes) => {
                if let Err(why) = SafeFile::write(path, &bytes) {
                    eprintln!("uncounted: saving {}: {why}", path.display());
                }
            }
            Err(why) => eprintln!("uncounted: encoding {}: {why}", path.display()),
        }
        self.saved_at = Some(now);
    }

    fn save_is_due(&self, now: i64) -> bool {
        self.saved_at
            .is_none_or(|at| !(at..at + SAVE_EVERY).contains(&now))
    }
}

fn start_with(spans: Spans) {
    *SPANS.lock().unwrap_or_else(PoisonError::into_inner) = spans;
}

pub fn read_from(path: &Path) -> io::Result<()> {
    let (opened, read) = Spans::opened(path);
    start_with(opened);
    read
}

pub fn keep_in(path: PathBuf) -> io::Result<()> {
    let (opened, read) = Spans::opened(&path);
    start_with(Spans {
        kept_in: Some(path),
        ..opened
    });
    read
}

pub fn tick() {
    tick_at(clock::now(), AwakeClock::now());
}

pub fn tick_at(wall: i64, awake: Duration) {
    let Ok(mut spans) = SPANS.lock() else { return };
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
    spans.forget(wall);
    if changed || spans.done.len() != before || spans.save_is_due(wall) {
        spans.save(wall);
    }
}

pub fn reset() {
    let Ok(mut spans) = SPANS.lock() else { return };
    if let Some(path) = spans.kept_in.take() {
        if let Err(why) = fs::remove_file(&path) {
            if why.kind() != io::ErrorKind::NotFound {
                eprintln!("uncounted: removing {}: {why}", path.display());
            }
        }
    }
    *spans = Spans::default();
}

pub fn paused(on: bool, now: i64) {
    let Ok(mut spans) = SPANS.lock() else { return };
    match (on, spans.paused_from) {
        (true, None) => spans.paused_from = Some(now),
        (false, Some(from)) => {
            spans.done.push((from, now));
            spans.paused_from = None;
            spans.forget(now);
            spans.save(now);
        }
        _ => {}
    }
}

pub fn is_paused() -> bool {
    SPANS.lock().is_ok_and(|spans| spans.paused_from.is_some())
}

pub fn since(from: i64, now: i64) -> i64 {
    let Ok(spans) = SPANS.lock() else {
        return 0;
    };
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
