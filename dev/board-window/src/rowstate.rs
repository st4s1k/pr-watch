// A runner's row in the Runners card: whether you paused it, and the state word and colour it shows. The pause comes
// first (the maintainer, 2026-10-30, quiz "Queue all three (Recommended)"): the Pause stops the session now, so a
// paused runner is not finishing its item. One colour per meaning: green builds, amber is paused or stopping, grey waits.
use crate::gatewords::GateWords;
use crate::read::holds;
use crate::reader::holds::{At, By, Holds};
use crate::reader::runner::{Runner, State};
use crate::theme::Tone;
use crate::Error;
use serde_json::Value;

/// The runners' own pauses, by lane: the main runner's is queue
pub const LANES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];

/// A runner's pause and state word, in its Runners row and its lane's header
pub struct RowState;

impl RowState {
    /// Whether the top Pause (all runners at once) is on
    pub fn top_paused(r: &Value) -> bool {
        holds(r).pause.is_some_and(|p| p.by == By::You)
    }

    /// Since when `lane`'s runner is paused by you: its own pause, else the top Pause; an error when that time is unreadable
    pub fn paused_by_you(r: &Value, lane: &str) -> Option<At> {
        Self::paused_in(&holds(r), lane)
    }

    /// `paused_by_you` on a read of the holds already made
    fn paused_in(held: &Holds, lane: &str) -> Option<At> {
        held.lanes.get(lane).cloned().or_else(|| held.pause.clone().filter(|p| p.by == By::You).map(|p| p.since))
    }

    /// Whether every runner is paused by you: the top Pause is on, or all five have their own
    pub fn all_paused(r: &Value) -> bool {
        let held = holds(r);
        LANES.iter().all(|lane| Self::paused_in(&held, lane).is_some())
    }

    /// The words for a planned restart: the stop file is put while the item still builds, and the runner restarts after it
    pub fn restart(runner: &Runner) -> Option<&'static str> {
        (runner.state == State::Restarting).then(|| if runner.building.is_some() { "Restarts after this item" } else { "Restarting" })
    }

    /// A runner's state word, its tone, and whether a session of its own runs. `lane` is the runner's lane key in the read
    /// (queue, bugs, testfix, tools, refactor); `runner` is what the reader made of it: one it could not read says why, in red
    pub fn of(r: &Value, lane: &str, runner: &Result<Runner, Error>) -> (String, Tone, bool) {
        let runner = match runner {
            Ok(runner) => runner,
            Err(why) => return (why.to_string(), Tone::Bad, false),
        };
        if !runner.running {
            return ("Not running".into(), Tone::Warn, false);
        }
        match Self::paused_by_you(r, lane) {
            Some(Ok(since)) if since.is_empty() => return ("Paused by you".into(), Tone::Warn, false),
            Some(Ok(since)) => return (format!("Paused by you · {since}"), Tone::Warn, false),
            Some(Err(why)) => return (format!("Paused by you · {why}"), Tone::Bad, false),
            None => {}
        }
        match runner.state {
            State::Restarting => (Self::restart(runner).unwrap_or("Restarting").into(), Tone::Warn, false),
            State::Stopping => ("Stopping".into(), Tone::Warn, false),
            State::Building => ("Building".into(), Tone::Good, true),
            State::Shipping => ("Shipping".into(), Tone::Good, false),
            State::Running => ("Running".into(), Tone::Good, false),
            State::Paused => {
                let (words, tone) = GateWords::hold(&runner.paused.clone().unwrap_or_default());
                (words, tone, false)
            }
            State::Waiting if lane == "queue" => ("Waiting for an item".into(), Tone::Plain, false),
            State::Waiting => ("Waiting".into(), Tone::Plain, false),
            State::Stopped | State::Off => ("Not running".into(), Tone::Warn, false), // a runner that runs is neither
        }
    }
}
