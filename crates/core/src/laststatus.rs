//! The last status read and when, so the My PRs band's reads inside ten seconds reuse it.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::sync::Mutex;
use std::time::Instant;

use crate::clock;
use serde_json::Value;

/// How long a kept status is reused, in seconds (the page's own poll is 10 s).
const FRESH: f64 = 10.0;

/// The last answer, when its read started and when it landed, under one lock. A read that started later replaces it.
/// Its age counts from the landing: a slow read running beside the page's poll never leaves a press without an answer.
#[derive(Default)]
pub struct LastStatus(Mutex<Option<Kept>>);

struct Kept {
    started: Instant,
    landed: Instant,
    answer: Value,
}

impl LastStatus {
    /// The moment a read starts: hand it to `keep` with the answer.
    pub fn start() -> Instant {
        Instant::now()
    }

    /// Keeps `answer`, read from `started` on, in place of the last unless the last started later: a slow read that
    /// ends after a newer one never puts its older state over it.
    pub fn keep(&self, started: Instant, answer: &Value) {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if kept.as_ref().is_none_or(|last| started >= last.started) {
            *kept = Some(Kept {
                started,
                landed: Instant::now(),
                answer: answer.clone(),
            });
        }
    }

    /// The kept answer while it landed under ten seconds ago, else none.
    pub fn recent(&self) -> Option<Value> {
        let kept = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let last = kept.as_ref()?;
        (clock::elapsed(last.landed) < FRESH).then(|| last.answer.clone())
    }
}

#[cfg(test)]
#[path = "tests/laststatus.rs"]
mod tests;
