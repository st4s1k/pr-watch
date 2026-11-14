// A lane's header row: its icon and name (the maintainer, 2026-10-30: "hard to distinguish which queue is which quickly
// visually"), its state as a pill, its counts as facts. The same row is drawn again, pinned (pin.rs).
use crate::after::by_needs;
use crate::cards::Head;
use crate::icons::Icon;
use crate::parts::{fact, Fact};
use crate::read::{gate_wait, Lane};
use crate::reader::flight::{Flight, InFlight};
use crate::reader::runner::State;
use crate::reader::shipping::StageState;
use crate::reader::stages::StageName;
use crate::theme::Tone;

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
        Some(n) => Fact { lit: true, ..fact(n, "done", Tone::Good) }, // new Done: the word is green too (the maintainer, 2026-11-08)
        None => fact("?", "done", Tone::Bad),
    }
}

/// Whether a groom session runs for the lane now: the Sessions card's groom session whose tmux tree is the runner's, or a sweep's
/// (no tree: lane ""), which grooms every lane (the maintainer, 2026-11-13: "I see Grooming only on the Features queue")
fn grooming(r: &serde_json::Value, lane: &str) -> bool {
    crate::read::sessions(r).runner.iter().any(|s| s.label == "groom" && (s.lane.is_empty() || s.lane == lane))
}

/// The parked count: amber, the word too, while any is parked (the maintainer, 2026-11-08: like done, but amber)
fn parked_fact(count: usize) -> Fact {
    match count {
        0 => fact(0, "parked", Tone::Plain),
        n => Fact { lit: true, ..fact(n, "parked", Tone::Warn) },
    }
}

/// The counts of a header, in the order they read: waiting, done (`None`: it could not be read), parked, later. Later is always
/// plain (the maintainer, 2026-11-14)
fn counts((waiting, done, parked, later): Counts) -> Vec<Fact> {
    vec![fact(waiting, "waiting", Tone::Plain), done_fact(done), parked_fact(parked), fact(later, "later", Tone::Plain)]
}

/// Waiting, done (`None`: not read), parked, later
type Counts = (usize, Option<usize>, usize, usize);

/// A lane's counts: what waits (not what builds now), its Done, its Parked and its Later
fn lane_counts(l: &Lane) -> Counts {
    (l.queue.rows.iter().filter(|x| !x.building).count(), l.done.as_ref().ok().map(Vec::len), l.parked.rows.len(), l.later.rows.len())
}

/// The Lanes title's counts: the lanes' added up, in the same look; one Done that could not be read makes the sum a "?"
pub fn totals(lanes: &[Lane]) -> Vec<Fact> {
    let each: Vec<_> = lanes.iter().map(lane_counts).collect();
    let done = each.iter().map(|c| c.1).sum::<Option<usize>>();
    counts((each.iter().map(|c| c.0).sum(), done, each.iter().map(|c| c.2).sum(), each.iter().map(|c| c.3).sum()))
}

/// `r`: the read, for a pause of yours, which goes before any step (the maintainer, 2026-10-31: "paused shows building")
pub fn lane_head(l: &Lane, r: &serde_json::Value) -> Head<'static> {
    let (words, tone, busy) = match crate::rowstate::paused_by_you(r, l.key) {
        Some(Ok(since)) if since.is_empty() => ("Paused by you".into(), Tone::Warn, false),
        Some(Ok(since)) => (format!("Paused by you · {since}"), Tone::Warn, false),
        _ => match l.runner.as_ref().ok().and_then(crate::rowstate::restart) {
            Some(words) => (words.into(), Tone::Warn, false), // before any step: the step shown would be stale
            None if grooming(r, l.key) => ("Grooming".into(), Tone::Good, true), // the runner's own groom session, past the gate and before the item
            None => state(l),
        },
    };
    // a pill with a short wait on it: the full words are its hover
    let tip = idle_words(l).filter(|_| idle_tag(l).as_deref() == Some(words.as_str())).filter(|full| *full != words);
    Head::new(l.title, l.name)
        .pill(words, tone, busy)
        .pill_tip(tip.unwrap_or_default())
        .facts(counts(lane_counts(l)))
        .icon(Some(icon(l.key)))
        .tree(true)
        .nested()
}

/// The step the lane is on, from its flight's first running or held stage: "Building · since 04:04", "Checking · cargo",
/// "Pushing", "Releasing v1.270.0", "Merging", "Going live"; none when no stage runs
pub fn step(flight: &Flight) -> Option<String> {
    let stage = flight.stages.iter().find(|s| matches!(s.state, StageState::Running | StageState::Held))?;
    Some(match (stage.name, stage.step.as_str(), flight.since.as_str()) {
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
    })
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
    match by_needs(l.queue.rows.iter().filter(|x| !x.building).collect()).first() { // the table's row 1
        Some(x) if !x.waits.is_empty() => Some(format!("Idle · {}", if short && !x.waits_short.is_empty() { &x.waits_short } else { &x.waits })),
        Some(_) => None,
        None if l.later.rows.is_empty() => None,
        None => Some(format!("Idle · {} in Later", l.later.rows.len())),
    }
}

/// The idle words in full
pub fn idle_words(l: &Lane) -> Option<String> {
    idle(l, false)
}

/// The idle words for the header's pill: the wait named short
fn idle_tag(l: &Lane) -> Option<String> {
    idle(l, true)
}

/// The header's state: the step it is on, what it waits for, or idle; and whether it builds
fn state(l: &Lane) -> (String, Tone, bool) {
    if let Some(words) = item(l).and_then(step) {
        return (words, Tone::Good, true);
    }
    let Ok(runner) = &l.runner else {
        return ("Not read".into(), Tone::Bad, false); // its reason is on the Runners card and in the header's count
    };
    if item(l).is_some() || runner.state == State::Building {
        return ("Building".into(), Tone::Good, true);
    }
    // no count after "Waits for Bugs": the runner's own count (36 in the saved read) is older than the Bugs lane's (24)
    match runner.bugs_wait {
        0 if gate_wait(l).is_some() => (format!("Paused for usage · {}", gate_wait(l).unwrap_or_default()), Tone::Warn, false),
        0 => (idle_tag(l).unwrap_or_else(|| "Idle".into()), Tone::Plain, false),
        _ => ("Waits for Bugs".into(), Tone::Plain, false),
    }
}

#[cfg(test)]
mod tests {
    use super::grooming;
    use serde_json::json;

    fn read(lane: &str) -> serde_json::Value {
        let s = json!({"label": "groom", "pid": "1", "minutes": 1, "lane": lane, "cost": {"Err": "x"}, "runs_on": {"Err": "x"}});
        json!({"sessions": {"runner": [s]}})
    }

    #[test]
    fn a_sweep_lights_every_lane() {
        for lane in ["queue", "bugs", "tools", "testfix", "refactor"] {
            assert!(grooming(&read(""), lane), "{lane}");
        }
    }

    #[test]
    fn a_lane_groom_lights_that_lane_only() {
        assert!(grooming(&read("bugs"), "bugs"));
        for lane in ["queue", "tools", "testfix", "refactor"] {
            assert!(!grooming(&read("bugs"), lane), "{lane}");
        }
    }
}
