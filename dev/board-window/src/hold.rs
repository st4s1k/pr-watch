// A press stays as pressed until its command answers, and for 1.5 s after (the old board's HOLD_MS, now for every press, the
// maintainer, 2026-11-13: "they revert after I do something"): a read that began before the press must not paint the old
// state back, so each new read gets the pending presses put on again (now.rs); the 1.5 s count starts when the command
// answers, as the commands run one after the other. A press that runs long greys its button (`busy`).
use crate::now::Press;
use serde_json::Value;
use std::time::{Duration, Instant};

pub const HOLD: Duration = Duration::from_millis(1500);

/// A running press shows as busy after this long (a quick command shows no flicker)
pub const BUSY_AFTER: Duration = Duration::from_millis(200);

/// A pending press: its words, its first call, when it was pressed and when its command answered
struct Held {
    what: String,
    args: Vec<String>,
    since: Instant,
    answered: Option<Instant>, // none while the command waits or runs
}

#[derive(Default)]
pub struct Holds(Vec<Held>);

impl Holds {
    /// A press `what` whose first call is `args`
    pub fn note(&mut self, what: &str, args: &[String]) {
        self.0.push(Held {
            what: what.to_string(),
            args: args.to_vec(),
            since: Instant::now(),
            answered: None,
        });
    }

    /// The press `what` was answered: it is held for HOLD more
    pub fn answered(&mut self, what: &str) {
        if let Some(h) = self
            .0
            .iter_mut()
            .find(|h| h.what == what && h.answered.is_none())
        {
            h.answered = Some(Instant::now());
        }
    }

    /// The press `what` failed: it is no longer held
    pub fn failed(&mut self, what: &str) {
        if let Some(i) = self
            .0
            .iter()
            .position(|h| h.what == what && h.answered.is_none())
        {
            self.0.remove(i);
        }
    }

    /// Puts on a new `read` the presses whose command still runs or answered less than HOLD ago; forgets the older ones
    pub fn over(&mut self, read: &mut Value) {
        self.0
            .retain(|h| h.answered.is_none_or(|at| at.elapsed() < HOLD));
        for h in &self.0 {
            Press::apply(read, &h.args);
        }
    }

    /// True while some press is pending: the switches and picks keep their values
    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// True when the press `what` runs and has run for BUSY_AFTER: its button greys
    pub fn busy(&self, what: &str) -> bool {
        self.0
            .iter()
            .any(|h| h.what == what && h.answered.is_none() && h.since.elapsed() >= BUSY_AFTER)
    }

    /// How long until the next press turns busy, when one is not yet
    pub fn busy_in(&self) -> Option<Duration> {
        self.0
            .iter()
            .filter(|h| h.answered.is_none())
            .filter_map(|h| BUSY_AFTER.checked_sub(h.since.elapsed()))
            .min()
    }
}
