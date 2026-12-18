use crate::gate::{calendar_of, resume_on, used_of};
use crate::pause::PauseLine;
use crate::reader::gaterule::Mode;
use crate::reader::holds::Holds;
use crate::reader::queue::QueueRow;
use crate::reader::runner::Runner;
use crate::reader::settings::Settings;
use crate::reader::usage::Usage;
use crate::rowstate::RowState;
use crate::snapshot::{Lane, Snapshot};
use crate::sources::Sources;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{json, Value};
use std::cell::Cell;

const RUNNERS: [&str; 5] = ["queue", "bugs", "testfix", "tools", "refactor"];
const CLAIM_MINUTES: i64 = 60;

thread_local! {
    static PLAINS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn plains() -> usize {
    PLAINS.with(Cell::get)
}

pub(crate) fn plain(t: &str) -> String {
    PLAINS.with(|p| p.set(p.get() + 1));
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.strip_suffix('.').unwrap_or(&t).to_string()
}

pub struct Room;

impl Room {
    fn off_subscription_set(s: &Settings, lane: &str) -> bool {
        Sources::off_subscription(s, if lane == "queue" { "" } else { lane })
    }

    fn off_subscription(read: &Value, lane: &str) -> bool {
        Self::off_subscription_set(&Snapshot::settings_of(read), lane)
    }

    fn still(cost: f64, spent: f64) -> f64 {
        (cost - spent).max(cost / 4.0)
    }

    fn still_spends(i: &QueueRow) -> f64 {
        Self::still(i.cost.unwrap_or(0.0), i.spent.unwrap_or(0.0))
    }

    fn held_in(holds: &Holds, runner: &Result<Runner, Error>, lane: &str) -> bool {
        holds.by_you(lane).is_some() || runner.as_ref().is_ok_and(|r| !r.running)
    }

    fn held(read: &Value, lane: &str) -> bool {
        RowState::paused_in(&Snapshot::holds_of(read), lane).is_some()
            || Snapshot::runner_of(read, lane).is_ok_and(|r| !r.running)
    }

    fn open_rows<'a>(own: &Holds, lane: &str, rows: &'a [QueueRow]) -> &'a [QueueRow] {
        let at = own
            .here
            .get(lane)
            .map(String::as_str)
            .filter(|t| !t.is_empty())
            .and_then(|id| rows.iter().position(|i| i.id == id));
        &rows[..at.unwrap_or(rows.len())]
    }

    pub(crate) fn claimable(read: &Value, lane: &str) -> Option<(QueueRow, Option<u32>)> {
        if Self::held(read, lane) {
            return None;
        }
        let rows = Snapshot::queue_of(read, lane).rows;
        let open = Self::open_rows(&Snapshot::holds_of(read), lane, &rows);
        open.iter()
            .find_map(|i| {
                let part = i.parts.as_ref()?.next_after(i.building)?;
                Some((i.clone(), Some(part)))
            })
            .or_else(|| open.iter().find(|i| !i.building).map(|i| (i.clone(), None)))
    }

    fn waiting(claim: &Value, read: &Value, lane: &str, now: Timestamp) -> f64 {
        let fresh = claim["at"]
            .as_str()
            .and_then(|at| at.parse::<Timestamp>().ok())
            .is_some_and(|at| now.duration_since(at).as_mins() < CLAIM_MINUTES);
        let listed = Self::claimable(read, lane).is_some_and(|(row, part)| {
            row.on_subscription()
                && claim["title"].as_str() == Some(row.title.as_str())
                && claim["part"].as_u64().and_then(|n| u32::try_from(n).ok()) == part
        });
        if fresh && listed {
            claim["cost"].as_f64().unwrap_or(0.0)
        } else {
            0.0
        }
    }

    pub(crate) fn running(read: &Value, asks: Option<&str>, claims: &Value, now: Timestamp) -> f64 {
        let others = RUNNERS
            .iter()
            .filter(|key| Some(**key) != asks && !Self::off_subscription(read, key));
        others
            .map(|key| {
                let rows = Snapshot::queue_of(read, key).rows;
                rows.iter()
                    .filter(|i| i.building && i.on_subscription())
                    .map(Self::still_spends)
                    .sum::<f64>()
                    + Self::waiting(&claims[*key], read, key, now)
            })
            .sum()
    }

    fn running_snap(snap: &Snapshot) -> f64 {
        RUNNERS
            .iter()
            .filter(|key| !Self::off_subscription_set(&snap.settings, key))
            .map(|key| {
                snap.lane(key)
                    .map(|l| l.queue.rows.as_slice())
                    .unwrap_or(&[])
                    .iter()
                    .filter(|i| i.building && i.on_subscription())
                    .map(Self::still_spends)
                    .sum::<f64>()
            })
            .sum()
    }

    fn pick_next_build(lanes: &[Lane], own: &Holds, set: &Settings) -> Option<QueueRow> {
        let turns: Vec<(Option<QueueRow>, bool)> = lanes
            .iter()
            .filter(|l| {
                l.runner.is_ok()
                    && !Self::held_in(own, &l.runner, l.key)
                    && !Self::off_subscription_set(set, l.key)
            })
            .map(|l| {
                let items = Self::open_rows(own, l.key, &l.queue.rows);
                (
                    items
                        .iter()
                        .find(|i| !i.building && i.on_subscription())
                        .cloned(),
                    !items.iter().any(|i| i.building),
                )
            })
            .collect();
        let first = |idle: bool| {
            turns
                .iter()
                .find(|(next, free)| next.is_some() && (*free || !idle))
        };
        first(true).or_else(|| first(false))?.0.clone()
    }

    pub(crate) fn next_build(read: &Value) -> Option<QueueRow> {
        let own = Snapshot::holds_of(read);
        let set = Snapshot::settings_of(read);
        Self::pick_next_build(&Snapshot::lanes_of(read), &own, &set)
    }

    pub fn of(read: &Value, u: &Usage, tz: &TimeZone) -> Value {
        let Some(unit) = u.week_unit.filter(|n| *n != 0.0) else {
            return Value::Null;
        };
        let Some(next) = Self::next_build(read) else {
            return Value::Null;
        };
        let flying = Self::running(read, None, &Value::Null, Timestamp::now());
        Self::room_value(u, tz, unit, &next, flying)
    }

    pub fn of_snap(snap: &Snapshot, u: &Usage, tz: &TimeZone) -> Value {
        let Some(unit) = u.week_unit.filter(|n| *n != 0.0) else {
            return Value::Null;
        };
        let Some(next) = Self::pick_next_build(&snap.lanes, &snap.holds, &snap.settings) else {
            return Value::Null;
        };
        let flying = Self::running_snap(snap);
        Self::room_value(u, tz, unit, &next, flying)
    }

    fn room_value(u: &Usage, tz: &TimeZone, unit: f64, next: &QueueRow, flying: f64) -> Value {
        let (running, cost) = (flying / unit, next.cost.unwrap_or(0.0) / unit);
        let Some(used) = u
            .series()
            .and_then(|s| s.points.last())
            .map(|p| p[1])
            .or_else(|| used_of(u))
        else {
            return Value::Null;
        };
        let opens = u.line().map_or("", |l| l.opens.as_str());
        let room = |fits: bool, at: Option<f64>| {
            json!({ "running": running, "cost": cost, "minutes": next.minutes, "fits": fits,
                "at": at, "opens": opens })
        };
        let Some(pause) = PauseLine::at(u, 0.0, tz) else {
            return Value::Null;
        };
        let pauses = u.gate.mode == Mode::Calendar
            && !u.line().is_some_and(|l| l.free)
            && calendar_of(u, tz).is_some_and(|c| PauseLine::mark(u, c) <= 100.0);
        if resume_on(u) || !pauses {
            return Value::Null;
        }
        let fits = used + running + cost <= pause;
        let at = if fits {
            None
        } else {
            PauseLine::room_at(u, used + running + cost, tz)
        };
        room(fits, at)
    }
}

#[cfg(test)]
#[path = "tests/room.rs"]
mod tests;
