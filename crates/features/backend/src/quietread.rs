use std::time::Duration;

use tokio::time::Instant;

pub const QUIET: Duration = Duration::from_millis(250);
pub const GAP: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuietRead {
    first: Option<Instant>,
    last: Option<Instant>,
    read_at: Option<Instant>,
    why: &'static str,
}

impl QuietRead {
    pub fn changed(&mut self, now: Instant, why: &'static str) {
        self.first.get_or_insert(now);
        self.last = Some(now);
        self.why = why;
    }

    pub fn due(&self) -> Option<Instant> {
        let (first, last) = (self.first?, self.last?);
        let settled = (last + QUIET).min(first + GAP);
        Some(self.read_at.map_or(settled, |at| settled.max(at + GAP)))
    }

    pub fn read(&mut self, now: Instant) -> &'static str {
        self.covered();
        self.read_at = Some(now);
        self.why
    }

    pub fn covered(&mut self) {
        self.first = None;
        self.last = None;
    }
}

#[cfg(test)]
#[path = "tests/quietread.rs"]
mod tests;
