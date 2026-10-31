// A lane's header row: its icon and name (the maintainer, 2026-10-30: "hard to distinguish which queue is which quickly
// visually"), its state as a pill, its counts as facts. The same row is drawn again, pinned (pin.rs).
use crate::cards::Head;
use crate::icons::Icon;
use crate::parts::{fact, Fact};
use crate::read::{gate_wait, text, Lane};
use crate::reader::runner::State;
use crate::theme::Tone;
use serde_json::Value;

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

/// The done count: green while some are new, a red "?" when the lane's Done could not be read
fn done_fact(l: &Lane) -> Fact {
    match &l.done {
        Ok(rows) if rows.is_empty() => fact(0, "done", Tone::Plain),
        Ok(rows) => fact(rows.len(), "done", Tone::Good),
        Err(_) => fact("?", "done", Tone::Bad),
    }
}

pub fn lane_head<'a>(l: &Lane<'a>) -> Head<'a> {
    let (words, tone, busy) = state(l);
    Head::new(l.title, l.name)
        .pill(words, tone, busy)
        .facts(vec![
            fact(l.queue.rows.len(), "waiting", Tone::Plain),
            done_fact(l),
            fact(
                l.parked.rows.len(),
                "parked",
                if l.parked.rows.is_empty() {
                    Tone::Plain
                } else {
                    Tone::Warn
                },
            ),
        ])
        .icon(Some(icon(l.key)))
        .tree(true)
}

/// The step the lane is on, from its flight's first running stage: "Building · since 04:04", "Checking · cargo",
/// "Pushing", "Releasing v1.270.0"; none when no stage runs
pub fn step(flight: &Value) -> Option<String> {
    let stage = flight["stages"].as_array()?.iter().find(|s| text(s, "state") == "running")?;
    let on = text(stage, "step");
    Some(match text(stage, "name") {
        "Build" => match text(flight, "since").split(" · ").next().unwrap_or("") {
            "" => "Building".into(),
            since => format!("Building · since {since}"),
        },
        "Check" if on.is_empty() => "Checking".into(),
        "Check" => format!("Checking · {on}"),
        "Push" => "Pushing".into(),
        "Merge" => "Merging".into(),
        "Release" if on.is_empty() => "Releasing".into(),
        "Release" => format!("Releasing {on}"),
        "Live" => "Going live".into(),
        other => other.to_string(),
    })
}

/// The header's state: the step it is on, what it waits for, or idle; and whether it builds
fn state(l: &Lane) -> (String, Tone, bool) {
    if let Some(words) = step(l.flight) {
        return (words, Tone::Good, true);
    }
    let Ok(runner) = &l.runner else {
        return ("Not read".into(), Tone::Bad, false); // its reason is on the Runners card and in the header's count
    };
    if !l.flight.is_null() || runner.state == State::Building {
        return ("Building".into(), Tone::Good, true);
    }
    // no count after "Waits for Bugs": the runner's own count (36 in the saved read) is older than the Bugs lane's (24)
    match runner.bugs_wait {
        0 if gate_wait(l).is_some() => (format!("Paused for usage · {}", gate_wait(l).unwrap_or_default()), Tone::Warn, false),
        0 => ("Idle".into(), Tone::Plain, false),
        _ => ("Waits for Bugs".into(), Tone::Plain, false),
    }
}
