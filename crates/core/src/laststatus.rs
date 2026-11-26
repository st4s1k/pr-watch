#![allow(clippy::disallowed_methods)]
use std::sync::Mutex;
use std::time::Instant;

use crate::clock;
use serde_json::Value;

const FRESH: f64 = 10.0;

#[derive(Default)]
pub struct LastStatus(Mutex<Option<Kept>>);

struct Kept {
    started: Instant,
    landed: Instant,
    answer: Value,
}

impl LastStatus {
    pub fn start() -> Instant {
        Instant::now()
    }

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
