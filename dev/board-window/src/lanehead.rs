// A lane's header row: its icon and name (the maintainer, 2026-10-30: "hard to distinguish which queue is which quickly
// visually"), its state as a pill, its counts as facts. The same row is drawn again, pinned (pin.rs).
use crate::cards::{Column, Head};
use crate::icons::Icon;
use crate::parts::{fact, Fact};
use crate::read::{gate_wait, Lane};
use crate::reader::flight::{Flight, InFlight};
use crate::reader::queue::QueueRow;
use crate::reader::runner::State;
use crate::reader::shipping::StageState;
use crate::reader::stages::StageName;
use crate::rowstate::RowState;
use crate::theme::Tone;

/// Waiting, done (`None`: not read), parked, later
type Counts = (usize, Option<usize>, usize, usize);

/// A lane's header row
pub struct LaneHead;

impl LaneHead {
    /// A lane's icon, from the board's own set (Lucide). No colour per lane: colour is for state. The features lane is the
    /// app's, so a window
    pub fn icon(lane: &str) -> Icon {
        match lane {
            "queue" => Icon::AppWindow,
            "bugs" => Icon::Bug,
            "testfix" => Icon::Flask,
            "tools" => Icon::Wrench,
            _ => Icon::Cog,
        }
    }

    /// The done count: green while some are new, a red "?" when the lane's Done could not be read (`None`)
    fn done_fact(count: Option<usize>) -> Fact {
        match count {
            Some(0) => fact(0, "done", Tone::Plain),
            Some(n) => Fact {
                lit: true,
                ..fact(n, "done", Tone::Good)
            }, // new Done: the word is green too (the maintainer, 2026-11-08)
            None => fact("?", "done", Tone::Bad),
        }
    }

    /// Whether a groom session runs for the lane now: the Sessions card's groom session whose tmux tree is the runner's, or one that grooms
    /// every lane: a sweep's (lane "sweep") or the Features runner's own (lane "", scope queues) (the maintainer, 2026-11-13: "I see Grooming only on the Features queue")
    pub fn grooming(r: &serde_json::Value, lane: &str) -> bool {
        crate::read::sessions(r).runner.iter().any(|s| {
            s.label == "groom"
                && (s.lane.is_empty()
                    || s.lane == crate::reader::sessions::SWEEP_LANE
                    || s.lane == lane)
        })
    }

    /// The parked count: amber, the word too, while any is parked (the maintainer, 2026-11-08: like done, but amber)
    fn parked_fact(count: usize) -> Fact {
        match count {
            0 => fact(0, "parked", Tone::Plain),
            n => Fact {
                lit: true,
                ..fact(n, "parked", Tone::Warn)
            },
        }
    }

    /// The later count: teal, the word too, while any is later (the maintainer, 2026-11-20: a colour like done and parked; teal, not violet, which is VIP's)
    fn later_fact(count: usize) -> Fact {
        match count {
            0 => fact(0, "later", Tone::Plain),
            n => Fact {
                lit: true,
                ..fact(n, "later", Tone::Later)
            },
        }
    }

    /// The counts of a header, in the order they read: waiting, done (`None`: it could not be read), parked, later. Later is
    /// teal while any (the maintainer, 2026-11-20)
    fn counts((waiting, done, parked, later): Counts) -> Vec<Fact> {
        vec![
            fact(waiting, "waiting", Tone::Plain),
            Self::done_fact(done),
            Self::parked_fact(parked),
            Self::later_fact(later),
        ]
    }

    /// A lane's counts: what waits (not what builds now), its Done, its Parked and its Later
    fn lane_counts(l: &Lane) -> Counts {
        (
            l.queue.rows.iter().filter(|x| !x.building).count(),
            l.done.as_ref().ok().map(Vec::len),
            l.parked.rows.len(),
            l.later.rows.len(),
        )
    }

    /// The lanes' done added up, as the Lanes title and the top bar's Done say it; `None` when one lane's Done could not be read
    pub fn done_total(lanes: &[Lane]) -> Option<usize> {
        lanes.iter().map(|l| Self::lane_counts(l).1).sum()
    }

    /// The Lanes title's counts: the lanes' added up, in the same look; one Done that could not be read makes the sum a "?"
    pub fn totals(lanes: &[Lane]) -> Vec<Fact> {
        let each: Vec<_> = lanes.iter().map(Self::lane_counts).collect();
        let done = Self::done_total(lanes);
        Self::counts((
            each.iter().map(|c| c.0).sum(),
            done,
            each.iter().map(|c| c.2).sum(),
            each.iter().map(|c| c.3).sum(),
        ))
    }

    /// `r`: the read, for a pause of yours, which goes before any step (the maintainer, 2026-10-31: "paused shows building")
    pub fn of(l: &Lane, r: &serde_json::Value) -> Head<'static> {
        let (words, tone, busy) = match RowState::paused_by_you(r, l.key) {
            Some(Ok(since)) if since.is_empty() => ("Paused by you".into(), Tone::Warn, false),
            Some(Ok(since)) => (format!("Paused by you · {since}"), Tone::Warn, false),
            _ => match l.runner.as_ref().ok().and_then(RowState::restart) {
                Some(words) => (words.into(), Tone::Warn, false), // before any step: the step shown would be stale
                None if Self::grooming(r, l.key) => ("Grooming".into(), Tone::Good, true), // the runner's own groom session, past the gate and before the item
                None => Self::state(l),
            },
        };
        // a pill with a short wait on it: the full words are its hover
        let tip = Self::idle_words(l)
            .filter(|_| Self::idle_tag(l).as_deref() == Some(words.as_str()))
            .filter(|full| *full != words);
        Head::new(l.title, l.name)
            .pill(words, tone, busy)
            .pill_tip(tip.unwrap_or_default())
            .facts(Self::counts(Self::lane_counts(l)))
            .icon(Some(Self::icon(l.key)))
            .column(Column::Full)
            .nested()
    }

    /// The step the lane is on, from its flight's first running or held stage: "Building · since 04:04", "Checking · cargo",
    /// "Pushing", "Releasing v1.270.0", "Merging", "Going live"; none when no stage runs
    pub fn step(flight: &Flight) -> Option<String> {
        let stage = flight
            .stages
            .iter()
            .find(|s| matches!(s.state, StageState::Running | StageState::Held))?;
        Some(
            match (stage.name, stage.step.as_str(), flight.since.as_str()) {
                (StageName::Build, _, "") => "Building".into(),
                (StageName::Build, _, since) => format!("Building · since {since}"),
                (StageName::Check, "", _) => "Checking".into(),
                (StageName::Check, "lock", _) => "Checking · waits for the cargo lock".into(),
                (StageName::Check, on, _) => format!("Checking · {on}"),
                (StageName::Push, ..) => "Pushing".into(),
                (StageName::Merge, ..) => "Merging".into(),
                (StageName::Release, "", _) => "Releasing".into(),
                (StageName::Release, on, _) => format!("Releasing {on}"),
                (StageName::Live, ..) => "Going live".into(),
            },
        )
    }

    /// The item in flight, when the lane has one
    fn item(l: &Lane) -> Option<&Flight> {
        match &l.flight {
            Ok(InFlight::Item(f)) => Some(f),
            _ => None,
        }
    }

    /// Why a lane that builds nothing is idle: its next item waits for a need, or only Later holds items; none when nothing says.
    /// `short`: the wait in the header's short words (a read saved before them has the full ones)
    fn idle(l: &Lane, short: bool) -> Option<String> {
        match QueueRow::by_needs(l.queue.rows.iter().filter(|x| !x.building).collect()).first() {
            // the table's row 1
            Some(x) if !x.waits.is_empty() => Some(format!(
                "Idle · {}",
                if short && !x.waits_short.is_empty() {
                    &x.waits_short
                } else {
                    &x.waits
                }
            )),
            Some(_) => None,
            None if l.later.rows.is_empty() => None,
            None => Some(format!("Idle · {} in Later", l.later.rows.len())),
        }
    }

    /// The idle words in full
    pub fn idle_words(l: &Lane) -> Option<String> {
        Self::idle(l, false)
    }

    /// The idle words for the header's pill: the wait named short
    fn idle_tag(l: &Lane) -> Option<String> {
        Self::idle(l, true)
    }

    /// The header's state: the step it is on, what it waits for, or idle; and whether it builds
    fn state(l: &Lane) -> (String, Tone, bool) {
        if let Some(words) = Self::item(l).and_then(Self::step) {
            return (words, Tone::Good, true);
        }
        let Ok(runner) = &l.runner else {
            return ("Not read".into(), Tone::Bad, false); // its reason is on the Runners card and in the header's count
        };
        if Self::item(l).is_some() || runner.state == State::Building {
            return ("Building".into(), Tone::Good, true);
        }
        // no count after "Waits for Bugs": the runner's own count (36 in the saved read) is older than the Bugs lane's (24)
        match runner.bugs_wait {
            0 if gate_wait(l).is_some() => (gate_wait(l).unwrap_or_default(), Tone::Plain, false),
            0 => (
                Self::idle_tag(l).unwrap_or_else(|| "Idle".into()),
                Tone::Plain,
                false,
            ),
            _ => ("Waits for Bugs".into(), Tone::Plain, false),
        }
    }
}
