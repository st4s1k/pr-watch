use super::chatroom::ChatRoom;
use super::logs::{Logs, Row};
use super::look::Pace;
use super::pause::Pause;
use super::week::{Reading, WeekAt};
use super::workday::Reserve;
use super::{World, WEEK};
use crate::reader::gaterule::{Gate, Mode};
use serde_json::Value;
use std::path::Path;

pub const WAITS: &str = "Build waits for room: ";

pub struct GateRun;

impl GateRun {
    fn args(rest: &[String]) -> (Option<f64>, f64, f64) {
        let (mut cost, mut running, mut bare) = (0.0, 0.0, Vec::new());
        let mut i = 0;
        while i < rest.len() {
            let word = rest[i].as_str();
            if word == "--lane" {
                i += 2;
            } else if (word == "--cost" || word == "--running") && i + 1 < rest.len() {
                if let Ok(n) = rest[i + 1].parse::<f64>() {
                    if word == "--cost" {
                        cost = n.max(0.0);
                    } else {
                        running = n.max(0.0);
                    }
                }
                i += 2;
            } else {
                bare.push(word);
                i += 1;
            }
        }
        (bare.first().and_then(|p| p.parse().ok()), cost, running)
    }

    fn num(x: f64) -> String {
        ((x * 1e4).round() / 1e4 + 0.0).to_string()
    }

    pub fn whole(x: f64) -> String {
        format!("{:.0}", x + 0.0).replace("-0", "0")
    }

    fn needs(cost: f64, running: f64) -> String {
        if cost == 0.0 && running == 0.0 {
            return String::new();
        }
        format!(
            " The builds running still need about {running:.1} % and this one about {cost:.1} %."
        )
    }

    fn when(w: &World, at: i64, now: i64) -> String {
        w.said(
            at,
            if w.said(at, "%Y-%m-%d") == w.said(now, "%Y-%m-%d") {
                "%H:%M"
            } else {
                "%a %H:%M"
            },
        )
    }

    fn ends(w: &World, back: Option<i64>, opens: i64, now: i64, over: &Path) -> String {
        let room = back.map_or("No".to_string(), |b| {
            format!("Room about {}, no", GateRun::when(w, b, now))
        });
        format!(" {room} pause from {}. Small fixes can go on; the maintainer lifts it for today with: date +%Y-%m-%d > {}", w.said(opens, "%a %H:%M"), over.display())
    }

    fn calendar_words(
        w: &World,
        g: &Gate,
        rows: &[Row],
        at: WeekAt,
        points: f64,
        need: (f64, f64),
        over: &Path,
    ) -> Option<(String, Option<i64>)> {
        let WeekAt { used, reset, now } = at;
        let (_, drop) = Pause::watch(w, g, rows, used, reset, now, points);
        let (cost, running) = if g.resume { (0.0, 0.0) } else { need };
        let follow = Pause::anchor(w, g, rows, used, reset, now);
        let gt = Pause::of(g, at, points, drop, cost + running, follow);
        if !gt.waits {
            return None;
        }
        let slack = if g.follow_line {
            let (line, until, room) = ChatRoom::room(used, now, reset, &w.tz);
            format!(
                ", the week's line is at {:.1} %, room {room:.1} % until {}",
                line.y0,
                ChatRoom::until_words(w, until, now)
            )
        } else {
            (if points == 0.0 {
                String::new()
            } else {
                format!(", {points:.0} % allowed")
            }) + &(if drop == 0.0 {
                String::new()
            } else {
                format!(", {:.0} % to go on after a pause", points - drop)
            })
        };
        let words = format!(
            "{WAITS}{used:.1} % of the week is used, the calendar is at {:.1} % ({}{slack}).{}{}",
            gt.calendar,
            Pace::side(used, gt.calendar),
            GateRun::needs(cost, running),
            GateRun::ends(w, gt.back, gt.opens, now, over)
        );
        Some((words, gt.back))
    }

    pub fn words(w: &World, rest: &[String], now: i64) -> Option<String> {
        crate::spend::tick(&w.tools, now);
        let file = w.json(&w.state("gate.json"));
        let g = Gate::read(file.as_ref());
        let answer = GateRun::answer(w, rest, now, false, (file.as_ref(), &g));
        let (_, cost, running) = GateRun::args(rest);
        let held = if cost + running > 0.0 {
            GateRun::answer(w, rest, now, true, (file.as_ref(), &g))
        } else {
            answer.clone()
        };
        Pause::hold(
            w,
            held.as_ref().map(|(_, back, reset)| (*reset, *back)),
            now,
        );
        answer.map(|(words, ..)| words)
    }

    fn answer(
        w: &World,
        rest: &[String],
        now: i64,
        bare: bool,
        (file, g): (Option<&Value>, &Gate),
    ) -> Option<(String, Option<i64>, i64)> {
        let (given, cost, running) = GateRun::args(rest);
        let (cost, running) = if bare { (0.0, 0.0) } else { (cost, running) };
        let none = file.is_none_or(|v| v.as_object().is_none_or(serde_json::Map::is_empty));
        let points = if none {
            given.unwrap_or_else(|| crate::spend::effective_points(g, now))
        } else {
            crate::spend::effective_points(g, now)
        };
        let over = w.state("gate-override");
        let (mode, need) = (g.mode, (cost, running));
        if mode == Mode::Whole {
            return None;
        }
        if mode == Mode::Calendar
            && std::fs::read_to_string(&over).is_ok_and(|t| t.trim() == w.said(now, "%Y-%m-%d"))
        {
            return None;
        }
        let rows = Logs::new(w).since(now - WEEK);
        let (used, reset) = Reading::week_now(w, now, &rows)?;
        if mode == Mode::Workdays {
            let r = Reserve::now(w, &rows, used, reset, now, g);
            return (used + cost + running > 100.0 - r.kept).then(|| {
                (
                    format!(
                        "{WAITS}{} % of the week is used; {}.{}",
                        GateRun::num(Pace::r1(used)),
                        r.words(),
                        GateRun::needs(cost, running)
                    ),
                    None,
                    reset,
                )
            });
        }
        GateRun::calendar_words(
            w,
            g,
            &rows,
            WeekAt { used, reset, now },
            points,
            need,
            &over,
        )
        .map(|(words, back)| (words, back, reset))
    }
}
