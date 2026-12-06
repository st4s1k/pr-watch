use crate::gatewords::GateWords;
use crate::parts::{fact, Fact};
use crate::read::{holds, runner as runner_of};
use crate::reader::holds::{At, By, Holds};
use crate::reader::runner::{Runner, State};
use crate::theme::Tone;
use crate::Error;
use serde_json::Value;

pub const LANES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];

pub struct RowState;

impl RowState {
    pub fn top_paused(r: &Value) -> bool {
        holds(r).pause.is_some_and(|p| p.by == By::You)
    }

    pub fn paused_by_you(r: &Value, lane: &str) -> Option<At> {
        Self::paused_in(&holds(r), lane)
    }

    fn paused_in(held: &Holds, lane: &str) -> Option<At> {
        held.by_you(lane).cloned()
    }

    pub fn all_paused(r: &Value) -> bool {
        let held = holds(r);
        LANES
            .iter()
            .all(|lane| Self::paused_in(&held, lane).is_some())
    }

    pub fn restart(runner: &Runner) -> Option<&'static str> {
        (runner.state == State::Restarting).then(|| {
            if runner.building.is_some() {
                "Restarts after this item"
            } else {
                "Restarting"
            }
        })
    }

    pub fn with_why(words: String, why: &str) -> String {
        if why.is_empty() {
            words
        } else {
            format!("{words} · {why}")
        }
    }

    pub fn counts(r: &Value) -> Vec<Fact> {
        let rows: Vec<(String, Tone, bool)> = LANES
            .iter()
            .map(|lane| Self::of(r, lane, &runner_of(r, lane)))
            .collect();
        let working = rows
            .iter()
            .filter(|(_, tone, _)| *tone == Tone::Good)
            .count();
        let paused = rows
            .iter()
            .filter(|(words, ..)| words.starts_with("Paused by you"))
            .count();
        let stopped = rows
            .iter()
            .filter(|(words, ..)| words.starts_with("Not running"))
            .count();
        Self::tally((working, "working"), paused, stopped)
    }

    pub fn tally((first, word): (usize, &str), paused: usize, stopped: usize) -> Vec<Fact> {
        let lit = |n: usize, what: &str, tone: Tone| Fact {
            lit: true,
            ..fact(n, what, tone)
        };
        let mut all = vec![if first > 0 {
            lit(first, word, Tone::Good)
        } else {
            fact(first, word, Tone::Plain)
        }];
        if paused > 0 {
            all.push(lit(paused, "paused", Tone::Warn));
        }
        if stopped > 0 {
            all.push(lit(stopped, "not running", Tone::Warn));
        }
        all
    }

    pub fn of(r: &Value, lane: &str, runner: &Result<Runner, Error>) -> (String, Tone, bool) {
        let runner = match runner {
            Ok(runner) => runner,
            Err(why) => return (why.to_string(), Tone::Bad, false),
        };
        let held = holds(r);
        if !runner.running {
            return (
                Self::with_why("Not running".into(), held.stop_why(lane)),
                Tone::Warn,
                false,
            );
        }
        let why = held.why_by_you(lane);
        match Self::paused_in(&held, lane) {
            Some(Ok(since)) if since.is_empty() => {
                return (
                    Self::with_why("Paused by you".into(), why),
                    Tone::Warn,
                    false,
                )
            }
            Some(Ok(since)) => {
                return (
                    Self::with_why(format!("Paused by you · {since}"), why),
                    Tone::Warn,
                    false,
                )
            }
            Some(Err(why)) => return (format!("Paused by you · {why}"), Tone::Bad, false),
            None => {}
        }
        match runner.state {
            State::Restarting => (
                Self::restart(runner).unwrap_or("Restarting").into(),
                Tone::Warn,
                false,
            ),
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
            State::Stopped | State::Off => (
                Self::with_why("Not running".into(), held.stop_why(lane)),
                Tone::Warn,
                false,
            ),
        }
    }
}
