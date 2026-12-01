use crate::cards::{Column, Head};
use crate::icons::Icon;
use crate::parts::{fact, Fact};
use crate::read::{gate_wait, Lane};
use crate::reader::buildcosts;
use crate::reader::flight::{Flight, InFlight};
use crate::reader::queue::QueueRow;
use crate::reader::runner::State;
use crate::reader::shipping::StageState;
use crate::reader::stages::StageName;
use crate::rowstate::RowState;
use crate::theme::Tone;

type Counts = (usize, Option<usize>, usize, usize);

pub struct LaneHead;

impl LaneHead {
    pub fn icon(lane: &str) -> Icon {
        match lane {
            "queue" => Icon::AppWindow,
            "bugs" => Icon::Bug,
            "testfix" => Icon::Flask,
            "tools" => Icon::Wrench,
            "digs" => Icon::Log,
            _ => Icon::Cog,
        }
    }

    fn done_fact(count: Option<usize>) -> Fact {
        match count {
            Some(0) => fact(0, "done", Tone::Plain),
            Some(n) => Fact {
                lit: true,
                ..fact(n, "done", Tone::Good)
            },
            None => fact("?", "done", Tone::Bad),
        }
    }

    pub fn grooming(r: &serde_json::Value, lane: &str) -> bool {
        crate::read::sessions(r).runner.iter().any(|s| {
            s.label == "groom"
                && (s.lane.is_empty()
                    || s.lane == crate::reader::sessions::SWEEP_LANE
                    || s.lane == lane)
        })
    }

    fn parked_fact(count: usize) -> Fact {
        match count {
            0 => fact(0, "parked", Tone::Plain),
            n => Fact {
                lit: true,
                ..fact(n, "parked", Tone::Warn)
            },
        }
    }

    fn later_fact(count: usize) -> Fact {
        match count {
            0 => fact(0, "later", Tone::Plain),
            n => Fact {
                lit: true,
                ..fact(n, "later", Tone::Later)
            },
        }
    }

    fn counts((waiting, done, parked, later): Counts) -> Vec<Fact> {
        vec![
            fact(waiting, "waiting", Tone::Plain),
            Self::done_fact(done),
            Self::parked_fact(parked),
            Self::later_fact(later),
        ]
    }

    fn lane_counts(l: &Lane) -> Counts {
        (
            l.queue.rows.iter().filter(|x| !x.building).count(),
            l.done.as_ref().ok().map(Vec::len),
            l.parked.rows.len(),
            l.later.rows.len(),
        )
    }

    fn lane_cost(l: &Lane) -> f64 {
        l.queue.rows.iter().fold(0.0, |sum, x| sum + x.left_cost())
    }

    fn week_fact(cost: f64, r: &serde_json::Value) -> Option<Fact> {
        let unit = crate::read::usage(r).week_unit.filter(|u| *u != 0.0)?;
        let sum = cost / unit;
        let value = if sum > 0.0 && sum < 0.1 {
            "under 0.1\u{a0}%".to_string()
        } else {
            format!("≈ {}\u{a0}%", buildcosts::round(sum, 1))
        };
        Some(fact(value, "of the week", Tone::Plain))
    }

    fn with_week(mut facts: Vec<Fact>, cost: f64, r: &serde_json::Value) -> Vec<Fact> {
        if let Some(week) = Self::week_fact(cost, r) {
            facts.insert(1, week);
        }
        facts
    }

    pub fn done_total(lanes: &[Lane]) -> Option<usize> {
        lanes.iter().map(|l| Self::lane_counts(l).1).sum()
    }

    pub fn totals(lanes: &[Lane], r: &serde_json::Value) -> Vec<Fact> {
        let each: Vec<_> = lanes.iter().map(Self::lane_counts).collect();
        let done = Self::done_total(lanes);
        let counts = Self::counts((
            each.iter().map(|c| c.0).sum(),
            done,
            each.iter().map(|c| c.2).sum(),
            each.iter().map(|c| c.3).sum(),
        ));
        Self::with_week(counts, lanes.iter().map(Self::lane_cost).sum(), r)
    }

    pub fn of(l: &Lane, r: &serde_json::Value) -> Head<'static> {
        let (words, tone, busy) = match RowState::paused_by_you(r, l.key) {
            Some(Ok(since)) if since.is_empty() => ("Paused by you".into(), Tone::Warn, false),
            Some(Ok(since)) => (format!("Paused by you · {since}"), Tone::Warn, false),
            _ => match l.runner.as_ref().ok().and_then(RowState::restart) {
                Some(words) => (words.into(), Tone::Warn, false),
                None if Self::grooming(r, l.key) => ("Grooming".into(), Tone::Good, true),
                None => Self::state(l),
            },
        };
        let tip = Self::idle_words(l)
            .filter(|_| Self::idle_tag(l).as_deref() == Some(words.as_str()))
            .filter(|full| *full != words);
        let facts = Self::with_week(Self::counts(Self::lane_counts(l)), Self::lane_cost(l), r);
        Head::new(l.title, l.name)
            .pill(words, tone, busy)
            .pill_tip(tip.unwrap_or_default())
            .facts(facts)
            .icon(Some(Self::icon(l.key)))
            .column(Column::Full)
            .nested()
    }

    pub fn step(flight: &Flight) -> Option<String> {
        let stage = flight
            .stages
            .iter()
            .find(|s| matches!(s.state, StageState::Running | StageState::Held))?;
        Some(
            match (stage.name, stage.step.as_str(), flight.since.as_str()) {
                (StageName::Plan, _, "") => "Planning".into(),
                (StageName::Plan, _, since) => format!("Planning · since {since}"),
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

    fn item(l: &Lane) -> Option<&Flight> {
        match &l.flight {
            Ok(InFlight::Item(f)) => Some(f),
            _ => None,
        }
    }

    fn idle(l: &Lane, short: bool) -> Option<String> {
        match QueueRow::by_needs(l.queue.rows.iter().filter(|x| !x.building).collect()).first() {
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

    pub fn idle_words(l: &Lane) -> Option<String> {
        Self::idle(l, false)
    }

    fn idle_tag(l: &Lane) -> Option<String> {
        Self::idle(l, true)
    }

    fn state(l: &Lane) -> (String, Tone, bool) {
        if let Some(words) = Self::item(l).and_then(Self::step) {
            return (words, Tone::Good, true);
        }
        let Ok(runner) = &l.runner else {
            return ("Not read".into(), Tone::Bad, false);
        };
        if let Some(words) = gate_wait(l) {
            return (words, Tone::Plain, false);
        }
        if runner.state == State::Building {
            return ("Building".into(), Tone::Good, true);
        }
        match runner.bugs_wait {
            0 => (
                Self::idle_tag(l).unwrap_or_else(|| "Idle".into()),
                Tone::Plain,
                false,
            ),
            _ => ("Waits for Bugs".into(), Tone::Plain, false),
        }
    }
}
