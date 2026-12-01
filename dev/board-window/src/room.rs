use crate::budget::{allowed_at, reaches_at};
use crate::gate::{builds_of, calendar_of, own_mode, resume_on, used_of};
use crate::pause::PauseLine;
use crate::read::{holds, lanes, queue, runner, settings};
use crate::reader::gaterule::Mode;
use crate::reader::holds::Holds;
use crate::reader::queue::QueueRow;
use crate::reader::usage::Usage;
use crate::rowstate::RowState;
use crate::sources::Sources;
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
    fn off_subscription(read: &Value, lane: &str) -> bool {
        Sources::off_subscription(&settings(read), if lane == "queue" { "" } else { lane })
    }

    fn still(cost: f64, spent: f64) -> f64 {
        (cost - spent).max(cost / 4.0)
    }

    fn still_spends(i: &QueueRow) -> f64 {
        Self::still(i.cost.unwrap_or(0.0), i.spent.unwrap_or(0.0))
    }

    fn held(read: &Value, lane: &str) -> bool {
        RowState::paused_by_you(read, lane).is_some()
            || runner(read, lane).is_ok_and(|r| !r.running)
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
        let rows = queue(read, lane).rows;
        let open = Self::open_rows(&holds(read), lane, &rows);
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
            claim["title"].as_str() == Some(row.title.as_str())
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
                let rows = queue(read, key).rows;
                rows.iter()
                    .filter(|i| i.building)
                    .map(Self::still_spends)
                    .sum::<f64>()
                    + Self::waiting(&claims[*key], read, key, now)
            })
            .sum()
    }

    fn next_build(read: &Value) -> Option<QueueRow> {
        let own = holds(read);
        let turns: Vec<(Option<QueueRow>, bool)> = lanes(read)
            .into_iter()
            .filter(|l| {
                l.runner.is_ok() && !Self::held(read, l.key) && !Self::off_subscription(read, l.key)
            })
            .map(|l| {
                let items = Self::open_rows(&own, l.key, &l.queue.rows);
                (
                    items.iter().find(|i| !i.building).cloned(),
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

    pub fn of(read: &Value, u: &Usage, tz: &TimeZone) -> Value {
        let Some(unit) = u.week_unit.filter(|n| *n != 0.0) else {
            return Value::Null;
        };
        let Some(next) = Self::next_build(read) else {
            return Value::Null;
        };
        let flying = Self::running(read, None, &Value::Null, Timestamp::now());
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
        let room = |fits: bool, at: Option<f64>, budget: bool| {
            let mut room = json!({ "running": running, "cost": cost, "minutes": next.minutes, "fits": fits,
                "at": at, "opens": opens });
            if budget {
                room["budget"] = json!(true);
            }
            room
        };
        if own_mode(u) {
            let free = u.line().is_some_and(|l| l.free);
            let (Some(allowed), Some(own)) =
                (allowed_at(u, 0.0, tz).filter(|_| !free), builds_of(u))
            else {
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
        room(fits, at, false)
    }
}

#[cfg(test)]
#[path = "tests/room.rs"]
mod tests;
