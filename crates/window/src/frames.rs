use std::time::{Duration, Instant};

use prw_types::clock;

const SLOW: Duration = Duration::from_millis(16);

#[derive(Default)]
pub struct Frames {
    began: Option<Instant>,
}

impl Frames {
    pub fn begin(&mut self) {
        self.began = Some(clock::begin());
    }

    pub fn end(&mut self) {
        if let Some(began) = self.began.take() {
            Self::after(began.elapsed());
        }
    }

    pub fn after(took: Duration) {
        if took >= SLOW {
            let ms = (took.as_secs_f64() * 10_000.0).round() / 10.0;
            tracing::info!(target: "spans", span = "window.frame", ms);
        }
    }
}
