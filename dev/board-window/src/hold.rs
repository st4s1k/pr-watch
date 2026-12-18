use crate::chart::Chart;
use crate::now::PressOp;
use crate::snapshot::Snapshot;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const HOLD: Duration = Duration::from_millis(1500);

pub const BUSY_AFTER: Duration = Duration::from_millis(200);

struct Held {
    what: String,
    op: Option<PressOp>,
    since: Instant,
    answered: Option<Instant>,
}

#[derive(Default)]
pub struct Holds(Vec<Held>);

impl Holds {
    pub fn note(&mut self, what: &str, op: Option<PressOp>) {
        self.0.push(Held {
            what: what.to_string(),
            op,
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

    pub fn prune(&mut self, next: &Snapshot) {
        self.0.retain(|h| {
            let Some(at) = h.answered else {
                return true;
            };
            let expired = h.op.is_none() || at.elapsed() >= HOLD;
            let agreed = h.op.as_ref().is_some_and(|op| op.agrees(next));
            !expired && !agreed
        });
    }

    pub fn apply_all(&self, base: &Arc<Snapshot>) -> Arc<Snapshot> {
        if !self.0.iter().any(|h| h.op.is_some()) {
            return Arc::clone(base);
        }
        let mut out = (**base).clone();
        for h in &self.0 {
            if let Some(op) = &h.op {
                op.apply(&mut out);
            }
        }
        if !Arc::ptr_eq(&out.usage, &base.usage) || !Arc::ptr_eq(&out.settings, &base.settings) {
            Chart::fill_snapshot(&mut out, &jiff::tz::TimeZone::system());
        }
        Arc::new(out)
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
