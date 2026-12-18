use crate::cmds::devhome::DevHome;
use crate::cmds::files::{object, say};
use crate::cmds::gateset::GateSet;
use crate::curve::HOUR;
use crate::gate::{now_ms, pace_ms};
use crate::gatebox::tenth;
use crate::queue::pairs::Pairs;
use crate::reader::gaterule::{Gate, Mode, SPEND_LANES};
use crate::reader::queue::QueueRow;
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::zigzag::climb_rate;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde_json::{json, Value};
use std::path::Path;

pub const SLOPE_MS: i64 = 12 * 3600 * 1000;
pub const SLOPE_X: f64 = 12.0 * HOUR;

pub fn end_ms(g: &Gate) -> Option<i64> {
    g.spend_end
        .or_else(|| (g.spend_until == "time").then_some(g.spend_at).flatten())
}

pub fn spend_now(g: &Gate, now: i64) -> f64 {
    if g.spend <= 0.0 {
        return 0.0;
    }
    let Some(end) = end_ms(g) else {
        return g.spend;
    };
    if now <= end {
        return g.spend;
    }
    let elapsed = now - end;
    if elapsed >= SLOPE_MS {
        return 0.0;
    }
    let frac = elapsed.to_f64().unwrap_or_default() / SLOPE_MS.to_f64().unwrap_or(1.0);
    g.spend * (1.0 - frac)
}

pub fn effective_points(g: &Gate, now: i64) -> f64 {
    if g.mode != Mode::Calendar || g.follow_line {
        return g.points;
    }
    g.points + spend_now(g, now)
}

pub fn sloping(g: &Gate, now: i64) -> bool {
    g.mode == Mode::Calendar
        && !g.follow_line
        && g.spend > 0.0
        && end_ms(g).is_some_and(|end| now >= end && now < end + SLOPE_MS)
}

pub fn read_key(lane: &str) -> &str {
    match lane {
        "app" => "queue",
        "tests" => "testfix",
        other => other,
    }
}

pub fn lane_empty(tools: &Path, lane: &str) -> bool {
    Pairs::at(DevHome::of(tools).join("queue"))
        .in_dir(lane)
        .is_empty()
}

fn until_lane(until: &str) -> &str {
    if until.is_empty() {
        "tools"
    } else {
        until
    }
}

pub fn tick(tools: &Path, now: i64) {
    let path = DevHome::of(tools).join("state/gate.json");
    let obj = object(&path);
    if obj.is_empty() {
        return;
    }
    let g = Gate::read(Some(&Value::Object(obj)));
    if g.mode != Mode::Calendar || g.follow_line || g.spend <= 0.0 {
        return;
    }
    let mut end = g.spend_end;
    if end.is_none() {
        if g.spend_until == "time" {
            if let Some(at) = g.spend_at.filter(|at| now >= *at) {
                let _ = GateSet::run(tools, &[json!({"spend_end": at}).to_string()], false);
                end = Some(at);
            }
        } else {
            let lane = until_lane(&g.spend_until);
            if SPEND_LANES.contains(&lane) && lane_empty(tools, lane) {
                let _ = GateSet::run(tools, &[json!({"spend_end": now}).to_string()], false);
                return;
            }
        }
    }
    if let Some(at) = end {
        if now >= at + SLOPE_MS {
            let clear = json!({
                "spend": 0,
                "spend_until": "",
                "spend_at": null,
                "spend_end": null,
            })
            .to_string();
            let _ = GateSet::run(tools, &[clear], false);
            say(
                tools,
                &format!("Spend now ended, the gate is back at {} %", tenth(g.points)),
            );
        }
    }
}

pub fn when_hm(ms: i64, tz: &TimeZone) -> String {
    Timestamp::from_millisecond(ms).map_or_else(
        |_| String::new(),
        |t| t.to_zoned(tz.clone()).strftime("%a %H:%M").to_string(),
    )
}

fn eta_of_rows(rows: &[QueueRow], u: &Usage, tz: &TimeZone) -> (usize, Option<i64>) {
    let count = rows.len();
    if count == 0 {
        return (0, None);
    }
    let cost: f64 = match u.pool {
        Some(pool) => {
            let want =
                crate::reader::sources::Step::Agy(pool, crate::reader::sources::Way::Subscription);
            rows.iter()
                .filter(|r| {
                    r.source == Some(want) || r.estimate.as_ref().is_some_and(|e| e.source == want)
                })
                .filter_map(|r| {
                    let est = r
                        .estimate
                        .as_ref()
                        .filter(|e| e.unit == crate::reader::estimate::CostUnit::QuotaPct)?;
                    let v = est.value?;
                    Some(
                        match r.parts.as_ref().and_then(|p| p.total.map(|t| (p.part, t))) {
                            Some((part, total)) if r.building => {
                                v * f64::from(total.saturating_sub(part)) / f64::from(total.max(1))
                            }
                            _ => v,
                        },
                    )
                })
                .sum()
        }
        None => rows
            .iter()
            .filter(|r| r.on_subscription())
            .map(QueueRow::claim_cost)
            .sum(),
    };
    let rate = u.series().and_then(|s| climb_rate(&s.points));
    let eta = rate.filter(|r| *r > 0.0 && cost > 0.0).and_then(|r| {
        let ms = (cost / r * 3600.0 * 1000.0).round().to_i64()?;
        Some(now_ms(u, tz) + ms)
    });
    (count, eta)
}

pub fn lane_eta(read: &Value, u: &Usage, lane: &str, tz: &TimeZone) -> (usize, Option<i64>) {
    let rows = Snapshot::queue_of(read, read_key(lane)).rows;
    eta_of_rows(&rows, u, tz)
}

pub fn lane_eta_snap(
    snap: &Snapshot,
    u: &Usage,
    lane: &str,
    tz: &TimeZone,
) -> (usize, Option<i64>) {
    let rows = snap
        .lane(read_key(lane))
        .map(|l| l.queue.rows.as_slice())
        .unwrap_or(&[]);
    eta_of_rows(rows, u, tz)
}

#[derive(Clone, Debug)]
pub struct Lift {
    pub full: f64,
    pub now_lift: f64,
    pub from_x: f64,
    pub end_x: Option<f64>,
    pub end_label: Option<String>,
}

impl Lift {
    pub fn at(&self, x: f64) -> f64 {
        if x < self.from_x {
            return 0.0;
        }
        let Some(end) = self.end_x else {
            return self.full;
        };
        if x <= end {
            return self.full;
        }
        if x >= end + SLOPE_X {
            return 0.0;
        }
        self.full * (1.0 - (x - end) / SLOPE_X)
    }

    pub fn end_mark(&self) -> Option<(f64, String)> {
        let (x, label) = (self.end_x?, self.end_label.as_ref()?);
        (x >= self.from_x && x <= 100.0).then(|| (x, label.clone()))
    }
}

fn build_lift(
    u: &Usage,
    tz: &TimeZone,
    eta_for: impl FnOnce(&str) -> (usize, Option<i64>),
) -> Option<Lift> {
    if u.gate.mode != Mode::Calendar || u.gate.follow_line || u.gate.spend <= 0.0 {
        return None;
    }
    let pace = pace_ms(u, tz)?;
    let now_lift = spend_now(&u.gate, pace.now);
    if now_lift <= 0.0 {
        return None;
    }
    let from_x = pace.x(pace.now.to_f64()?);
    let (end_ms, end_label) = if let Some(end) = u.gate.spend_end {
        (Some(end), None)
    } else if u.gate.spend_until == "time" {
        let label = u
            .gate
            .spend_at
            .map(|at| format!("Spend now ends\n{}", when_hm(at, tz)));
        (u.gate.spend_at, label)
    } else {
        let lane = until_lane(&u.gate.spend_until);
        let (_, eta) = eta_for(lane);
        let label = eta.map(|at| format!("Lane empty\nabout {}", when_hm(at, tz)));
        (eta, label)
    };
    let end_x = end_ms.and_then(|ms| Some(pace.x(ms.to_f64()?)));
    Some(Lift {
        full: u.gate.spend,
        now_lift,
        from_x,
        end_x,
        end_label,
    })
}

pub fn lift_of(read: &Value, u: &Usage, tz: &TimeZone) -> Option<Lift> {
    build_lift(u, tz, |lane| lane_eta(read, u, lane, tz))
}

pub fn lift_of_snap(snap: &Snapshot, u: &Usage, tz: &TimeZone) -> Option<Lift> {
    build_lift(u, tz, |lane| lane_eta_snap(snap, u, lane, tz))
}
