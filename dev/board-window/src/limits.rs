use crate::clock::Clock;
use crate::curve::{free_x, pause_y, shape_of, WEEK_MS};
use crate::gate::{points_of, resume_of, At};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use crate::whole::Whole;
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
    fn curve(u: &Usage, from: f64, to: f64, drop: f64) -> Vec<At> {
        let sh = shape_of(&u.gate);
        let mut path = vec![];
        let mut x = from;
        while x <= to {
            let y = pause_y(&sh, from, x, drop);
            path.push([x, y.min(100.0)]);
            if y >= 100.0 {
                break;
            }
            x += STEP;
        }
        path
    }

    pub fn ring(room: &Value, start: i64, now_y: f64) -> Option<At> {
        let at = room.as_object().and(room["at"].as_f64())?;
        let spend = room["running"].as_f64().unwrap_or(0.0) + room["cost"].as_f64().unwrap_or(0.0);
        Some([(at - start.to_f64()?) / WEEK_MS * 100.0, now_y + spend])
    }

    pub fn limits(u: &Usage, room: &Value, tz: &TimeZone) -> Value {
        let Some(s) = u.series() else {
            return json!({});
        };
        let mode = u.gate.mode;
        let calendar = mode == Mode::Calendar && points_of(u) > 0.0;
        let line = |drop: f64| calendar.then(|| Self::curve(u, 0.0, s.opens, drop));
        let go_on = line(points_of(u) - resume_of(u)).filter(|_| resume_of(u) < points_of(u));
        let start = Clock::iso(&s.start, tz);
        let quiet = matches!(mode, Mode::Calendar | Mode::Budget | Mode::Rate).then_some(s.opens);
        let free = start
            .filter(|_| mode == Mode::Auto)
            .and_then(|st| free_x(&shape_of(&u.gate), st + Whole::of(WEEK_MS), tz));
        let ring = start
            .zip(s.points.last())
            .and_then(|(st, now)| Self::ring(room, st, now[1]));
        json!({ "pause": line(0.0), "go_on": go_on, "quiet": quiet, "free": free, "ring": ring })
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

    pub fn line_of(mode: Mode, key: &str) -> Option<&'static str> {
        Some(match key {
            "points" | "pause_start" => "pause",
            "corner" if mode == Mode::Calendar => "pause",
            "gap" => "go_on",
            "keep" | "keep_day" | "floor" => "steps",
            "budget" | "rate_now" | "rate_start" | "rate" | "start" | "under" | "corner" => {
                "builds"
            }
            "free_day" | "free_hour" => "free",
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
