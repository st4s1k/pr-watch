use crate::clock::Clock;
use crate::curve::{pause_cal, pause_y, shape_in, Shape, WEEK_MS};
use crate::gate::{points_of, At, FREE_MS};
use crate::gatebox::tenth;
use crate::pause::PauseLine;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::spend::Lift;
use eframe::egui::{Context, Id};
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

const STEP: f64 = 0.1;
const HEAD: f64 = 1.10;
const TOP: f64 = 104.0;
const CAP_TOP: f64 = 200.0;

pub struct Limits;

impl Limits {
    fn base_shape(u: &Usage) -> Shape {
        Shape {
            points: u.gate.points,
            ..shape_in(u)
        }
    }

    fn curve(u: &Usage, from: f64, to: f64, drop: f64, lift: Option<&Lift>) -> Vec<At> {
        let base = Self::base_shape(u);
        let mut path = vec![];
        let mut x = from;
        while x <= to {
            let sh = Shape {
                points: base.points + lift.map_or(0.0, |l| l.at(x)),
                ..base
            };
            let y = pause_cal(&sh, x, drop);
            path.push([x, y.min(100.0)]);
            if y >= 100.0 {
                break;
            }
            x += STEP;
        }
        path
    }

    fn spend_band(u: &Usage, to: f64, lift: &Lift) -> Value {
        let base_sh = Self::base_shape(u);
        let mut base = vec![];
        let mut top = vec![];
        let mut x = lift.from_x.max(0.0);
        while x <= to {
            let extra = lift.at(x);
            let y0 = pause_y(&base_sh, 0.0, x, 0.0).min(100.0);
            let sh = Shape {
                points: base_sh.points + extra,
                ..base_sh
            };
            let y1 = pause_y(&sh, 0.0, x, 0.0).min(100.0);
            base.push([x, y0]);
            top.push([x, y1]);
            if extra <= 0.0 || y0 >= 100.0 {
                break;
            }
            x += STEP;
        }
        if top.len() < 2 {
            return Value::Null;
        }
        let end = lift.end_mark().map(|at| json!(at));
        json!({
            "base": base,
            "top": top,
            "label": format!("+{} %", tenth(lift.now_lift)),
            "end": end,
        })
    }

    pub fn ring(room: &Value, start: i64, now_y: f64) -> Option<At> {
        let at = room.as_object().and(room["at"].as_f64())?;
        let spend = room["running"].as_f64().unwrap_or(0.0) + room["cost"].as_f64().unwrap_or(0.0);
        Some([(at - start.to_f64()?) / WEEK_MS * 100.0, now_y + spend])
    }

    pub fn limits(u: &Usage, room: &Value, lift: Option<&Lift>, tz: &TimeZone) -> Value {
        let opens = u
            .series()
            .map_or(100.0 - FREE_MS / WEEK_MS * 100.0, |s| s.opens);
        let mode = u.gate.mode;
        let calendar = mode == Mode::Calendar && points_of(u) > 0.0 && !u.gate.follow_line;
        let from = if calendar {
            Some(0.0)
        } else if mode == Mode::Calendar && u.gate.follow_line {
            u.follow.map(|[x0, _]| x0)
        } else {
            None
        };
        let line =
            |drop: f64| from.map(|f| Self::curve(u, f, opens, drop, lift.filter(|_| calendar)));
        let gap = PauseLine::gap_of(u);
        let go_on = (gap > 0.0).then(|| line(gap)).flatten();
        let spend = lift
            .filter(|_| calendar)
            .map_or(Value::Null, |l| Self::spend_band(u, opens, l));
        let quiet = (mode == Mode::Calendar).then_some(opens);
        let ring = u.series().and_then(|s| {
            let start = Clock::iso(&s.start, tz)?;
            Self::ring(room, start, s.points.last()?[1])
        });
        json!({ "pause": line(0.0), "go_on": go_on, "spend": spend, "quiet": quiet, "ring": ring })
    }

    pub fn top(u: &Usage) -> f64 {
        let high = u.series().map_or(0.0, |s| {
            s.extra
                .iter()
                .chain(&s.points)
                .map(|p| p[1])
                .fold(0.0, f64::max)
        });
        if u.series()
            .is_some_and(|s| s.extra_cap.is_some() && !s.extra.is_empty())
        {
            return CAP_TOP.max(high);
        }
        if high > 100.0 {
            high * HEAD
        } else {
            TOP
        }
    }

    pub fn line_of(key: &str) -> Option<&'static str> {
        Some(match key {
            "points" | "spend" | "pause_start" | "corner" => "pause",
            "gap" => "go_on",
            "keep_day" => "steps",
            _ => return None,
        })
    }

    fn lit_id() -> Id {
        Id::unique("board-window-limit-lit")
    }

    pub fn lit(ctx: &Context) -> Option<String> {
        ctx.data(|d| d.get_temp::<String>(Self::lit_id()))
    }

    pub fn light(ctx: &Context, line: Option<&str>) {
        if Self::lit(ctx).as_deref() == line {
            return;
        }
        ctx.data_mut(|d| match line {
            Some(l) => {
                d.insert_temp(Self::lit_id(), l.to_string());
            }
            None => d.remove::<String>(Self::lit_id()),
        });
        ctx.request_repaint();
    }
}
