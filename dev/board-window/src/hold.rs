use crate::now::Press;
use crate::snapshot::Snapshot;
use std::time::{Duration, Instant};

pub const HOLD: Duration = Duration::from_millis(1500);

pub const BUSY_AFTER: Duration = Duration::from_millis(200);

struct Held {
    what: String,
    args: Vec<String>,
    since: Instant,
    answered: Option<Instant>,
}

#[derive(Default)]
pub struct Holds(Vec<Held>);

impl Holds {
    pub fn note(&mut self, what: &str, args: &[String]) {
        self.0.push(Held {
            what: what.to_string(),
            args: args.to_vec(),
            since: Instant::now(),
            answered: None,
        });
    }

    pub fn answered(&mut self, what: &str) {
        if let Some(h) = self
            .0
            .iter_mut()
            .find(|h| h.what == what && h.answered.is_none())
        {
            h.answered = Some(Instant::now());
        }
    }

    pub fn failed(&mut self, what: &str) {
        if let Some(i) = self
            .0
            .iter()
            .position(|h| h.what == what && h.answered.is_none())
        {
            self.0.remove(i);
        }
    }

    pub fn over(&mut self, snap: &mut Snapshot) {
        self.0
            .retain(|h| h.answered.is_none_or(|at| at.elapsed() < HOLD));
        for h in &self.0 {
            Press::apply(snap, &h.args);
        }
    }

    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn busy(&self, what: &str) -> bool {
        self.0
            .iter()
            .any(|h| h.what == what && h.answered.is_none() && h.since.elapsed() >= BUSY_AFTER)
    }

    pub fn busy_in(&self) -> Option<Duration> {
        self.0
            .iter()
            .filter(|h| h.answered.is_none())
            .filter_map(|h| BUSY_AFTER.checked_sub(h.since.elapsed()))
            .min()
    }
}
