// A number box keeps its new number for 1.5 s after the press (the old board's HOLD_MS): a read that began before the
// press must not move it back, or a quick run of steps loses some; the 1.5 s count starts when the command answers, as
// the commands run one after the other. A failed gate-set puts the old number back.
use crate::now::field_of;
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const HOLD: Duration = Duration::from_millis(1500);

/// A held usage field: the press that set it, the value before and after, and when
struct Held {
    what: String,
    old: Value,
    new: Value,
    answered: Option<Instant>, // none while the command waits or runs
}

#[derive(Default)]
pub struct Holds(HashMap<&'static str, Held>);

impl Holds {
    /// A gate-set press `what` with `args`, applied to the read; `before` is the read as it was
    pub fn note(&mut self, what: &str, args: &[String], before: &Value) {
        if args.first().map(String::as_str) != Some("gate-set") {
            return;
        }
        let keys: Value = serde_json::from_str(args.get(1).map_or("", String::as_str)).unwrap_or_default();
        for (key, new) in keys.as_object().into_iter().flatten() {
            let Some(field) = field_of(key) else { continue };
            let (old, new) = (before["usage"][field].clone(), new.clone());
            self.0.insert(field, Held { what: what.to_string(), old, new, answered: None });
        }
    }

    /// The press `what` was answered: its numbers are held for HOLD more
    pub fn answered(&mut self, what: &str) {
        for h in self.0.values_mut().filter(|h| h.what == what) {
            h.answered = Some(Instant::now());
        }
    }

    /// Puts back, in a new `read`, the numbers whose command still runs or answered less than HOLD ago; forgets the
    /// older ones
    pub fn over(&mut self, read: &mut Value) {
        self.0.retain(|_, h| h.answered.is_none_or(|at| at.elapsed() < HOLD));
        for (field, h) in &self.0 {
            read["usage"][*field] = h.new.clone();
        }
    }

    /// The press `what` failed: its numbers go back to what they were
    pub fn failed(&mut self, what: &str, read: &mut Value) {
        self.0.retain(|field, h| {
            let mine = h.what == what;
            if mine {
                read["usage"][*field] = h.old.clone();
            }
            !mine
        });
    }
}
