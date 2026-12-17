use crate::cards::Head;
use crate::gatewords::GateWords;
use crate::parts::{fact, Fact};
use crate::prioritypill::PriorityPill;
use crate::read::{gate_wait, Lane};
use crate::reader::buildcosts;
use crate::reader::estimate::{CostUnit, Estimate, SourceTotal};
use crate::reader::flight::{Flight, InFlight};
use crate::reader::items::Priority;
use crate::reader::queue::QueueRow;
use crate::reader::runner::State;
use crate::reader::shipping::StageState;
use crate::reader::sources::Step;
use crate::reader::stages::StageName;
use crate::reader::stuck::Tone as Stuck;
use crate::rowstate::RowState;
use prw_ui::icons::Icon;
use prw_ui::theme::Tone;

struct Counts {
    waiting: usize,
    urgent: usize,
    done: Option<usize>,
    parked: usize,
    blocked: usize,
    blocked_tip: Option<String>,
    later: usize,
}

pub struct LaneHead;

impl LaneHead {
    pub fn icon(lane: &str) -> Icon {
        match lane {
            "queue" => Icon::AppWindow,
            "bugs" => Icon::Bug,
            "testfix" => Icon::Flask,
            "tools" => Icon::Wrench,
            "digs" => Icon::Logs,
            _ => Icon::Gear,
        }
    }

    fn done_fact(count: Option<usize>) -> Fact {
        match count {
            Some(0) => fact(0, "done", Tone::Plain),
            Some(n) => Fact {
                lit: true,
                ..fact(n, "done", Tone::Green)
            },
            None => fact("?", "done", Tone::Red),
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
                ..fact(n, "parked", Tone::Amber)
            },
        }
    }

    fn blocked_fact(count: usize, tip: Option<String>) -> Fact {
        match count {
            0 => fact(0, "blocked", Tone::Plain),
            n => Fact {
                lit: true,
                tip,
                ..fact(n, "blocked", Tone::Amber)
            },
        }
    }

    fn blocked_tip<'a>(rows: impl Iterator<Item = &'a QueueRow>) -> Option<String> {
        let lines: Vec<String> = rows.map(|r| format!("{} · {}", r.title, r.waits)).collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    fn later_fact(count: usize) -> Fact {
        match count {
            0 => fact(0, "later", Tone::Plain),
            n => Fact {
                lit: true,
                ..fact(n, "later", Tone::Teal)
            },
        }
    }

    fn urgent_fact(count: usize) -> Option<Fact> {
        let level = Priority::Urgent;
        (count > 0).then(|| Fact {
            lit: true,
            ..fact(count, level.word(), PriorityPill(level).tone())
        })
    }

    fn counts(c: &Counts) -> Vec<Fact> {
        let mut facts = vec![fact(c.waiting, "waiting", Tone::Plain)];
        facts.extend(Self::urgent_fact(c.urgent));
        facts.push(Self::done_fact(c.done));
        facts.push(Self::parked_fact(c.parked));
        facts.push(Self::blocked_fact(c.blocked, c.blocked_tip.clone()));
        facts.push(Self::later_fact(c.later));
        facts
    }

    fn lane_counts(l: &Lane) -> Counts {
        let waiting = || l.queue.rows.iter().filter(|x| !x.building);
        let blocked: Vec<&QueueRow> = waiting().filter(|x| x.held()).collect();
        Counts {
            waiting: waiting().count(),
            urgent: waiting().filter(|x| x.priority == Priority::Urgent).count(),
            done: l.done.as_ref().ok().map(Vec::len),
            parked: l.parked.rows.len(),
            blocked: blocked.len(),
            blocked_tip: Self::blocked_tip(blocked.into_iter()),
            later: l.later.rows.len(),
        }
    }

    fn row_source(row: &QueueRow) -> Step {
        row.source
            .or_else(|| row.estimate.as_ref().map(|e| e.source))
            .unwrap_or(Step::Subscription)
    }

    pub fn source_totals(rows: &[QueueRow], week_unit: Option<f64>) -> Vec<SourceTotal> {
        let waiting: Vec<&QueueRow> = rows.iter().filter(|x| !x.building).collect();
        let unit = week_unit.filter(|u| *u != 0.0);
        if waiting.is_empty() {
            return vec![];
        }
        let mut out = Vec::new();
        for step in Step::ALL {
            let group: Vec<&QueueRow> = waiting
                .iter()
                .copied()
                .filter(|x| Self::row_source(x) == step)
                .collect();
            if group.is_empty() {
                continue;
            }
            match step {
                Step::Subscription => {
                    let Some(u) = unit else {
                        continue;
                    };
                    let sum = group.iter().fold(0.0, |acc, x| acc + x.left_cost()) / u;
                    let value = if sum > 0.0 && sum < 0.1 {
                        "under 0.1\u{a0}%".to_string()
                    } else {
                        format!("≈ {}\u{a0}%", buildcosts::round(sum, 1))
                    };
                    out.push(SourceTotal {
                        source: step,
                        value,
                        what: "Claude week".to_string(),
                    });
                }
                s if s.is_api() => {
                    let vals: Vec<f64> = group
                        .iter()
                        .filter_map(|x| {
                            x.estimate
                                .as_ref()
                                .filter(|e| e.unit == CostUnit::Dollars)
                                .and_then(|e| e.value)
                        })
                        .collect();
                    let (value, what) = if vals.is_empty() {
                        (
                            "no estimate".to_string(),
                            format!("on {} yet", step.short_name()),
                        )
                    } else {
                        let sum: f64 = vals.iter().sum();
                        (
                            format!("≈ ${:.2}", buildcosts::round(sum, 2)),
                            step.short_name().to_string(),
                        )
                    };
                    out.push(SourceTotal {
                        source: step,
                        value,
                        what,
                    });
                }
                _ => {
                    let pcts: Vec<f64> = group
                        .iter()
                        .filter_map(|x| {
                            x.estimate
                                .as_ref()
                                .filter(|e| e.unit == CostUnit::QuotaPct)
                                .and_then(|e| e.value)
                        })
                        .collect();
                    let tokens: Vec<f64> = group
                        .iter()
                        .filter_map(|x| {
                            x.estimate
                                .as_ref()
                                .filter(|e| e.unit == CostUnit::Tokens)
                                .and_then(|e| e.value)
                        })
                        .collect();
                    let (value, what) = if !pcts.is_empty() {
                        let sum: f64 = pcts.iter().sum();
                        (
                            format!("≈ {}\u{a0}%", Estimate::whole_or_tenth(sum)),
                            format!("{} quota", Estimate::family_name(step)),
                        )
                    } else if !tokens.is_empty() {
                        let sum: f64 = tokens.iter().sum();
                        (
                            format!("≈ {}", Estimate::format_tokens(sum)),
                            step.short_name().to_string(),
                        )
                    } else {
                        (
                            "no estimate".to_string(),
                            format!("on {} yet", step.short_name()),
                        )
                    };
                    out.push(SourceTotal {
                        source: step,
                        value,
                        what,
                    });
                }
            }
        }
        out
    }

    pub fn total_lines(rows: &[QueueRow], week_unit: Option<f64>) -> Vec<String> {
        Self::source_totals(rows, week_unit)
            .into_iter()
            .map(|t| format!("{} {}", t.value, t.what))
            .collect()
    }

    fn with_totals(mut facts: Vec<Fact>, rows: &[QueueRow], r: &serde_json::Value) -> Vec<Fact> {
        let unit = crate::read::usage(r).week_unit;
        for (i, total) in Self::source_totals(rows, unit).into_iter().enumerate() {
            facts.insert(1 + i, fact(total.value, total.what, Tone::Plain));
        }
        facts
    }

    pub fn done_total(lanes: &[Lane]) -> Option<usize> {
        lanes.iter().map(|l| Self::lane_counts(l).done).sum()
    }

    pub fn totals(lanes: &[Lane], r: &serde_json::Value) -> Vec<Fact> {
        let each: Vec<_> = lanes.iter().map(Self::lane_counts).collect();
        let in_flight_urgent = lanes
            .iter()
            .filter(|l| Self::item(l).is_some_and(|f| f.priority == Priority::Urgent))
            .count();
        let blocked_rows = lanes
            .iter()
            .flat_map(|l| l.queue.rows.iter())
            .filter(|x| !x.building && x.held());
        let counts = Self::counts(&Counts {
            waiting: each.iter().map(|c| c.waiting).sum(),
            urgent: each.iter().map(|c| c.urgent).sum::<usize>() + in_flight_urgent,
            done: Self::done_total(lanes),
            parked: each.iter().map(|c| c.parked).sum(),
            blocked: each.iter().map(|c| c.blocked).sum(),
            blocked_tip: Self::blocked_tip(blocked_rows),
            later: each.iter().map(|c| c.later).sum(),
        });
        let rows: Vec<QueueRow> = lanes
            .iter()
            .flat_map(|l| l.queue.rows.iter().cloned())
            .collect();
        Self::with_totals(counts, &rows, r)
    }

    pub fn running_workers(r: &serde_json::Value, l: &Lane) -> u32 {
        let up = |l: &Lane| l.runner.as_ref().is_ok_and(|r| r.running);
        u32::from(up(l))
            + u32::try_from(
                crate::read::workers(r, l.key, l.title, l.name)
                    .iter()
                    .filter(|w| up(w))
                    .count(),
            )
            .unwrap_or(u32::MAX)
    }

    pub fn short_workers(r: &serde_json::Value, l: &Lane) -> Option<String> {
        let own = if l.key == "queue" { "" } else { l.key };
        let set = crate::read::settings(r)
            .lanes
            .get(own)
            .map_or(1, |s| s.workers);
        let running = Self::running_workers(r, l);
        let by_hand = RowState::paused_by_you(r, l.key).is_some()
            || l.runner.as_ref().is_ok_and(|r| r.stopped.is_some());
        (!by_hand && running > 0 && running < set)
            .then(|| format!("{running} of {set} workers running"))
    }

    pub fn of(l: &Lane, r: &serde_json::Value) -> Head<'static> {
        let held = crate::read::holds(r);
        let why = held.why_by_you(l.key);
        let paused_by = format!("Paused by {}", held.who(l.key));
        let (words, tone, busy) = match RowState::paused_by_you(r, l.key) {
            Some(Ok(since)) if since.is_empty() => {
                (RowState::with_why(paused_by, why), Tone::Amber, false)
            }
            Some(Ok(since)) => (
                RowState::with_why(format!("{paused_by} · {since}"), why),
                Tone::Amber,
                false,
            ),
            _ => match l.runner.as_ref().ok().and_then(RowState::restart) {
                Some(words) => (words.into(), Tone::Amber, false),
                None if Self::grooming(r, l.key) => ("Grooming".into(), Tone::Green, true),
                None => Self::state(l),
            },
        };
        let stuck_tip = l
            .stuck
            .as_ref()
            .filter(|_| words.starts_with("Stuck"))
            .map(|row| row.what.clone());
        let tip = stuck_tip.or_else(|| {
            Self::idle_words(l)
                .filter(|_| Self::idle_tag(l).as_deref() == Some(words.as_str()))
                .filter(|full| *full != words)
        });
        let facts = Self::with_totals(Self::counts(&Self::lane_counts(l)), &l.queue.rows, r);
        let urgent_flight = Self::item(l)
            .map(|f| f.priority)
            .filter(|p| *p == Priority::Urgent);
        let short = Self::short_step(&words);
        Head::new(l.title, l.name)
            .pill(words, tone, busy)
            .pill_short(short)
            .pill_tip(tip.unwrap_or_default())
            .priority_pill(urgent_flight)
            .facts(facts)
            .icon(Some(Self::icon(l.key)))
            .nested()
    }

    fn short_step(words: &str) -> Option<String> {
        let (stage, _) = words.split_once(" · since ")?;
        matches!(stage, "Planning" | "Building").then(|| stage.to_string())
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

    fn stuck_words(l: &Lane) -> String {
        let stage = Self::item(l).and_then(|f| {
            f.stages.iter().find(|s| s.stuck).or_else(|| {
                f.stages
                    .iter()
                    .find(|s| matches!(s.state, StageState::Running | StageState::Held))
            })
        });
        let Some(s) = stage else {
            return "Stuck".into();
        };
        let said: Vec<&str> = [s.name.word(), &s.value, &s.unit]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect();
        format!("Stuck · {}", said.join(" "))
    }

    pub fn wait_chip(raw: &str, gate: Option<String>) -> Option<(String, Tone, bool)> {
        let raw = raw.trim();
        if raw.is_empty() || raw == crate::reader::holds::OFF_WHY {
            return None;
        }
        let words = if let Some(rest) = raw.strip_prefix("waits: ") {
            if let Some(n) = rest.strip_suffix(" bugs queued") {
                format!("Waits for {n} App bugs")
            } else {
                format!("Waits for {rest}")
            }
        } else if raw.starts_with("paused by the usage gate") {
            gate?
        } else if raw.starts_with("Waits") {
            raw.to_string()
        } else {
            let mut chars = raw.chars();
            let c = chars.next()?;
            format!("{}{}", c.to_uppercase(), chars.as_str())
        };
        Some((words, Tone::Muted, false))
    }

    fn state(l: &Lane) -> (String, Tone, bool) {
        if let Some(r) = l.runner.as_ref().ok().filter(|r| r.held()) {
            return (format!("Held · {}", r.mac_held), Tone::Muted, false);
        }
        if let Some(row) = &l.stuck {
            let tone = if row.tone == Stuck::Error {
                Tone::Red
            } else {
                Tone::Amber
            };
            return (Self::stuck_words(l), tone, false);
        }
        if let Some(words) = Self::item(l).and_then(Self::step) {
            return (words, Tone::Green, true);
        }
        let Ok(runner) = &l.runner else {
            return ("Not read".into(), Tone::Red, false);
        };
        if let Some(words) = gate_wait(l) {
            return (words, Tone::Muted, false);
        }
        if runner.state == State::Building {
            return ("Building".into(), Tone::Green, true);
        }
        if !runner.wait_for.is_empty() {
            return (format!("Waits for {}", runner.wait_for), Tone::Muted, false);
        }
        if runner.release_suite {
            return ("Release suite".into(), Tone::Green, true);
        }
        if runner.state == State::Shipping {
            return ("Shipping".into(), Tone::Green, true);
        }
        if runner.state == State::Running {
            return ("Running".into(), Tone::Green, true);
        }
        if runner.state == State::Paused {
            let (words, tone) = GateWords::hold(&runner.paused.clone().unwrap_or_default());
            return (words, tone, false);
        }
        match runner.bugs_wait {
            0 => (
                Self::idle_tag(l).unwrap_or_else(|| "Idle".into()),
                Tone::Muted,
                false,
            ),
            _ => ("Waits for App bugs".into(), Tone::Muted, false),
        }
    }
}

#[cfg(test)]
#[path = "tests/lanehead.rs"]
mod tests;
