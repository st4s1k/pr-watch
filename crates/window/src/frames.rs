use std::time::{Duration, Instant};

use prw_types::clock;

const SLOW: Duration = Duration::from_millis(16);

#[derive(Default)]
pub struct Frames {
    began: Option<Instant>,
    spent: Duration,
}

impl Frames {
    pub fn begin(&mut self) {
        self.spent = Duration::ZERO;
        self.resume();
    }

    pub fn resume(&mut self) {
        self.began = Some(clock::begin());
    }

    pub fn pause(&mut self) {
        if let Some(began) = self.began.take() {
            self.spent += began.elapsed();
        }
    }

    pub fn end(&mut self) {
        self.pause();
        Self::after(std::mem::take(&mut self.spent));
    }

    pub fn after(took: Duration) {
        if took >= SLOW {
            let ms = (took.as_secs_f64() * 10_000.0).round() / 10.0;
            tracing::info!(target: "spans", span = "window.frame", ms);
        }
    }
}
