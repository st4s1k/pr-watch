// The gate's room at now, for the Day view (the maintainer, 2026-10-13: "would be nice to see the hysteresis visualized
// in the chart"): what the builds running still spend and the next build's cost, in % of the week, as the runners' gate
// counts them; whether that build fits under the pause line now, and when its room comes when it does not. Only with the
// resume line off (the maintainer, 2026-10-14: "only show next build fits if resume is off"). In the modes with a line
// of their own always, against that line (budget: true). A lane on Antigravity spends none of the
// week. As the terminal board's dayroom.ts roomOf (gone with it) and loops/gate.rs, which the runners' gate uses.
use crate::budget::{allowed_at, reaches_at};
use crate::gate::{builds_of, calendar_of, own_mode, resume_on, used_of};
use crate::pause::{pause_at, pause_mark, room_at};
use crate::read::{holds, lanes, settings};
use crate::reader::gaterule::Mode;
use crate::reader::queue::QueueRow;
use crate::reader::usage::Usage;
use crate::{rowstate, sources};
use jiff::tz::TimeZone;
use serde_json::{json, Value};

/// A title without its extra spaces and one closing full stop, as the board matches "pause here" to an item
pub(crate) fn plain(t: &str) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.strip_suffix('.').unwrap_or(&t).to_string()
}

/// A lane on Antigravity spends none of the week (its settings key: "" for the features runner)
fn on_agy(read: &Value, lane: &str) -> bool {
    sources::on_agy(&settings(read), if lane == "queue" { "" } else { lane })
}

/// What a build in flight still spends, M units: its cost less what it spent; past its cost a quarter of it more
pub(crate) fn still(cost: f64, spent: f64) -> f64 {
    (cost - spent).max(cost / 4.0)
}

fn still_spends(i: &QueueRow) -> f64 {
    still(i.cost.unwrap_or(0.0), i.spent.unwrap_or(0.0))
}

/// What the builds in flight in the five lanes still spend, M units
fn in_flight(read: &Value) -> f64 {
    lanes(read)
        .into_iter()
        .filter(|l| !on_agy(read, l.key))
        .flat_map(|l| l.queue.rows)
        .filter(|i| i.building)
        .map(|i| still_spends(&i))
        .sum()
}

/// The next build the gate looks at: the first waiting item of a runner with no build in flight (it asks the gate now),
/// else the first waiting item of any, in the runners' order. A runner stopped, off, paused by you or on Antigravity
/// takes no turn, and none of its items from its "pause here" on
fn next_build(read: &Value) -> Option<QueueRow> {
    let (held, own) = (rowstate::top_paused(read), holds(read));
    let turns: Vec<(Option<QueueRow>, bool)> = lanes(read)
        .into_iter()
        .filter(|l| l.runner.as_ref().is_ok_and(|r| r.running) && !held && !own.lanes.contains_key(l.key) && !on_agy(read, l.key))
        .map(|l| {
            let items = l.queue.rows;
            let at = own.here.get(l.key)
                .map(String::as_str)
                .filter(|t| !t.is_empty())
                .and_then(|t| items.iter().position(|i| plain(&i.title) == plain(t)));
            let items = &items[..at.unwrap_or(items.len())];
            (items.iter().find(|i| !i.building).cloned(), !items.iter().any(|i| i.building))
        })
        .collect();
    let waiting = |idle: bool| {
        turns
            .iter()
            .find(|(next, free)| next.is_some() && (*free || !idle))
    };
    waiting(true).or_else(|| waiting(false))?.0.clone()
}

/// The room at now as the Day view says it: running, cost, minutes, fits, at, opens (and budget: true against the
/// builds' own line); null with the gate off or not pausing (the week's last 12 h), the week's unit not known, or no
/// next build in a runner that takes turns
pub fn room_of(read: &Value, u: &Usage, tz: &TimeZone) -> Value {
    let Some(unit) = u.week_unit.filter(|n| *n != 0.0) else {
        return Value::Null;
    };
    let Some(next) = next_build(read) else {
        return Value::Null;
    };
    let (running, cost) = (in_flight(read) / unit, next.cost.unwrap_or(0.0) / unit);
    let Some(used) = u.series().and_then(|s| s.points.last()).map(|p| p[1]).or_else(|| used_of(u)) else {
        return Value::Null; // what the week used is not known
    };
    let opens = u.line().map_or("", |l| l.opens.as_str());
    let room = |fits: bool, at: Option<f64>, budget: bool| {
        let mut room = json!({ "running": running, "cost": cost, "minutes": next.minutes, "fits": fits,
            "at": at, "opens": opens });
        if budget {
            room["budget"] = json!(true);
        }
        room
    };
    if own_mode(u) {
        // the room under the builds' own line now, and the week under 100 %; none in the week's last 12 h
        let free = u.line().is_some_and(|l| l.free);
        let (Some(allowed), Some(own)) = (allowed_at(u, 0.0, tz).filter(|_| !free), builds_of(u)) else {
            return Value::Null;
        };
        let fits = own + running + cost <= allowed && used + running + cost <= 100.0;
        let at = if fits {
            None
        } else {
            reaches_at(u, own + running + cost, tz)
        };
        return room(fits, at, true);
    }
    // the pause line: a calendar gate that pauses now, with the resume line off
    let Some(pause) = pause_at(u, 0.0, tz) else {
        return Value::Null;
    };
    let pauses = u.gate.mode == Mode::Calendar
        && !u.line().is_some_and(|l| l.free)
        && calendar_of(u, tz).is_some_and(|c| pause_mark(u, c) <= 100.0);
    if resume_on(u) || !pauses {
        return Value::Null;
    }
    let fits = used + running + cost <= pause;
    let at = if fits {
        None
    } else {
        room_at(u, used + running + cost, tz)
    };
    room(fits, at, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::lanes::GatePause;
    use crate::reader::runner::{Runner, State};
    use crate::reader::settings::{Settings, Source};

    fn runner() -> Result<Runner, String> {
        Ok(Runner { running: true, state: State::Waiting, paused: None::<GatePause>, stopped: None, bugs_wait: 0, building: None, ship: None })
    }

    /// The features runner (key "queue", settings key "") builds `a` and waits with `b`; the bug runner builds `x`
    fn world(features_on_agy: bool, switch: bool) -> Value {
        let item = |t: &str, building: bool| QueueRow { title: t.into(), building, cost: Some(30.0), spent: Some(10.0), ..QueueRow::default() };
        let mut set = Settings { antigravity_on: switch, ..Settings::default() };
        set.lanes.get_mut("").unwrap().source = Ok(if features_on_agy { Source::Antigravity } else { Source::Subscription });
        json!({
            "runners": {"queue": runner(), "bugs": runner()},
            "queues": {"queue": {"rows": [item("a", true), item("b", false)]}, "bugs": {"rows": [item("x", true)]}},
            "settings": set,
        })
    }

    #[test]
    fn a_lane_on_antigravity_spends_none_and_takes_no_turn() {
        let on = world(true, true);
        assert_eq!(in_flight(&on), 20.0, "only the bug runner's x: 30 less 10");
        assert!(next_build(&on).is_none(), "the bug runner has no waiting item, the features runner takes no turn");
        let off = world(true, false);
        assert_eq!(in_flight(&off), 40.0, "the switch off: the subscription, a counts");
        assert_eq!(next_build(&off).unwrap().title, "b");
        assert_eq!(in_flight(&world(false, true)), 40.0, "picked another source: a counts");
    }
}
