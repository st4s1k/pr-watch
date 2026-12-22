use crate::parts::{fact, Fact};
use crate::reader::holds::{At, By, Holds};
use crate::reader::runner::{Runner, State};
use crate::said::Said;
use crate::snapshot::Snapshot;
use crate::Error;
use prw_ui::theme::Tone;

pub const LANES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];

pub struct RowState;

impl RowState {
    pub fn top_paused(snap: &Snapshot) -> bool {
        snap.holds
            .pause
            .as_ref()
            .is_some_and(|p| p.by != By::Network)
    }

    pub fn paused_by_you(snap: &Snapshot, lane: &str) -> Option<At> {
        Self::paused_in(&snap.holds, lane)
    }

    pub(crate) fn paused_in(held: &Holds, lane: &str) -> Option<At> {
        held.by_you(lane).cloned()
    }

    pub fn all_paused(snap: &Snapshot) -> bool {
        LANES
            .iter()
            .all(|lane| Self::paused_in(&snap.holds, lane).is_some())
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

    pub fn counts(snap: &Snapshot) -> Vec<Fact> {
        let rows: Vec<(Said, Tone, bool)> = LANES
            .iter()
            .map(|lane| {
                let err = Err(Error::Unread("not read".into()));
                let runner = snap.lane(lane).map_or(&err, |l| &l.runner);
                Self::of(snap, lane, runner)
            })
            .collect();
        let working = rows
            .iter()
            .filter(|(_, tone, _)| *tone == Tone::Green)
            .count();
        let paused = rows
            .iter()
            .filter(|(said, ..)| said.words.starts_with("Paused by "))
            .count();
        let stopped = rows
            .iter()
            .filter(|(said, ..)| said.words.starts_with("Not running"))
            .count();
        Self::tally((working, "working"), paused, stopped)
    }

    pub fn tally((first, word): (usize, &str), paused: usize, stopped: usize) -> Vec<Fact> {
        let lit = |n: usize, what: &str, tone: Tone| Fact {
            lit: true,
            ..fact(n, what, tone)
        };
        let mut all = vec![if first > 0 {
            lit(first, word, Tone::Green)
        } else {
            fact(first, word, Tone::Plain)
        }];
        if paused > 0 {
            all.push(lit(paused, "paused", Tone::Amber));
        }
        if stopped > 0 {
            all.push(lit(stopped, "not running", Tone::Amber));
        }
        all
    }

    pub fn of(snap: &Snapshot, lane: &str, runner: &Result<Runner, Error>) -> (Said, Tone, bool) {
        let runner = match runner {
            Ok(runner) => runner,
            Err(why) => return (Said::whole(why.to_string()), Tone::Red, false),
        };
        let held = &snap.holds;
        let not_running = || Said::with_why("Not running".into(), held.stop_why(lane));
        if !runner.running {
            return (not_running(), Tone::Amber, false);
        }
        let why = held.why_by_you(lane);
        let paused_by = format!("Paused by {}", held.who(lane));
        match Self::paused_in(held, lane) {
            Some(Ok(since)) if since.is_empty() => {
                return (Said::with_why(paused_by, why), Tone::Amber, false)
            }
            Some(Ok(since)) => {
                return (
                    Said::with_why(format!("{paused_by} · {since}"), why),
                    Tone::Amber,
                    false,
                )
            }
            Some(Err(why)) => {
                return (
                    Said::whole(format!("{paused_by} · {why}")),
                    Tone::Red,
                    false,
                )
            }
            None => {}
        }
        let (words, tone, busy) = match runner.state {
            State::Restarting => (
                Self::restart(runner).unwrap_or("Restarting"),
                Tone::Amber,
                false,
            ),
            State::Stopping => ("Stopping", Tone::Amber, false),
            State::Building => ("Building", Tone::Green, true),
            State::Shipping => ("Shipping", Tone::Green, false),
            State::Running => ("Running", Tone::Green, false),
            State::Paused => ("Paused", Tone::Muted, false),
            State::Waiting if lane == "queue" => ("Waiting for an item", Tone::Muted, false),
            State::Waiting => ("Waiting", Tone::Muted, false),
            State::Stopped | State::Off => return (not_running(), Tone::Amber, false),
        };
        (Said::whole(words), tone, busy)
    }
}
