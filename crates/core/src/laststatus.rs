use std::sync::Mutex;
use std::time::Instant;

use prw_types::clock;

const FRESH: f64 = 10.0;

#[derive(Default)]
pub struct LastStatus<T>(Mutex<Option<Kept<T>>>);

struct Kept<T> {
    started: Instant,
    landed: Instant,
    answer: T,
}

impl<T: Clone> LastStatus<T> {
    pub fn keep(&self, started: Instant, answer: &T) {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.as_ref().is_none_or(|last| started >= last.started) {
            *kept = Some(Kept {
                started,
                landed: Instant::now(),
                answer: answer.clone(),
            });
        }
    }

    pub fn recent(&self) -> Option<T> {
        let kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let last = kept.as_ref()?;
        (clock::elapsed(last.landed) < FRESH).then(|| last.answer.clone())
    }
}

#[cfg(test)]
#[path = "tests/laststatus.rs"]
mod tests;
