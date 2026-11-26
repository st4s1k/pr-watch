use super::builds::Builds;
use super::lineask::LineAsk;
use super::lines::{BudgetGate, Line, Track, DAY_SECS};
use super::logs::{Logs, Row};
use super::look::Pace;
use super::pause::Pause;
use super::week::{Reading, WeekAt};
use super::workday::Workday;
use super::{World, WEEK};
use crate::reader::gaterule::{Gate, Mode};
use serde_json::Value;
use std::path::Path;

pub const WAITS: &str = "Build waits for room: ";

const UNKNOWN_WAIT: i64 = 5 * 60 * 1000;

pub struct GateRun;

impl GateRun {
    fn lane(rest: &[String]) -> &str {
        rest.iter()
            .position(|a| a == "--lane")
            .and_then(|i| rest.get(i + 1))
            .map_or("", String::as_str)
    }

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
                        cost = n.max(0.0)
                    } else {
                        running = n.max(0.0)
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

    fn tenth(x: f64) -> String {
        let said = format!("{x:.1}");
        if said == "-0.0" {
            "0.0".into()
        } else {
            said
        }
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

    fn auto_why(
        w: &World,
        bg: &BudgetGate,
        own: f64,
        used: f64,
        l: &Line,
        keep: f64,
        reset: i64,
    ) -> String {
        if used + keep >= 100.0 || l.per_sec <= 0.0 {
            return format!(
                "nothing is left for the builds this week; builds wait until {}.",
                w.said(reset, "%a %H:%M")
            );
        }
        if bg.full {
            return format!(
                "{} % of the week is used; {} % is kept for your own work.",
                GateRun::num(Pace::r1(used)),
                GateRun::num(keep)
            );
        }
        format!("the builds used {} % today; their line is at {} % ({:.1} % a day: what is left over the time to the reset).", GateRun::tenth(own - l.y0), GateRun::tenth(bg.line - l.y0), l.per_sec * DAY_SECS)
    }

    fn builds_words(
        w: &World,
        g: &Gate,
        rows: &[Row],
        (used, reset): (f64, i64),
        now: i64,
        need: (f64, f64),
        over: Option<&Path>,
    ) -> Option<(String, Option<i64>)> {
        let (cost, running) = need;
        let mode = g.mode;
        let Builds {
            own, track, work, ..
        } = Builds::watch(w, g, rows, used, reset, now);
        let top = Builds::top(mode, g, now, reset, work, &w.tz);
        let (keep, bg) = (
            100.0 - top,
            track.gate(
                own,
                used,
                now,
                Builds::opens(mode, reset),
                cost + running,
                top,
            ),
        );
        if !bg.waits {
            return None;
        }
        let past = format!(
            "{} % of the week is used, and the builds would take it past 100 %.",
            GateRun::num(Pace::r1(used))
        );
        let (needs, room) = (
            GateRun::needs(cost, running),
            bg.back
                .filter(|_| used + keep < 100.0)
                .map_or(String::new(), |b| {
                    format!(" Room about {}.", GateRun::when(w, b, now))
                }),
        );
        let why = match (&track, mode) {
            (Track::Curve(_), _) if bg.full => past,
            (Track::Curve(c), _) => format!(
                "the builds used {:.1} %; their line is at {:.1} % ({:.1} % under the calendar)",
                own, bg.line, Track::calendar(c.at0, c.reset, now) - bg.line
            ) + ".",
            (Track::Line(l), Mode::AutoDaily) => GateRun::auto_why(w, &bg, own, used, l, keep, reset),
            (_, _) if bg.full => past,
            (Track::Line(_), Mode::Rate) => format!(
                "the builds used {} % of the week; their line is at {} % ({} % at the week's start, then {} % a day).",
                GateRun::tenth(own), GateRun::tenth(bg.line), GateRun::num(g.rate_start), GateRun::num(g.rate)
            ),
            _ => format!("the builds used {} % of the week, their budget line is at {:.0} % ({} % at the reset).", GateRun::num(Pace::r1(own)), bg.line, GateRun::num(g.budget)),
        };
        let tail = if mode.is_auto() {
            room
        } else {
            over.map_or(String::new(), |o| {
                GateRun::ends(w, bg.back, bg.opens, now, o)
            })
        };
        Some((format!("{WAITS}{why}{needs}{tail}"), bg.back))
    }

    fn has_figures(rest: &[String]) -> bool {
        rest.windows(2)
            .any(|p| (p[0] == "--cost" || p[0] == "--running") && p[1].parse::<f64>().is_ok())
    }

    fn line_words(
        w: &World,
        rest: &[String],
        (used, reset): (f64, i64),
        now: i64,
        (cost, running): (f64, f64),
    ) -> Option<(String, Option<i64>)> {
        let need = cost + running;
        let known = GateRun::has_figures(rest);
        if known && need <= 0.0 {
            return None;
        }
        let l = Line::week(used, now, reset);
        let since = LineAsk::since(w, GateRun::lane(rest), reset, now).unwrap_or(now);
        let climb = if !known {
            UNKNOWN_WAIT
        } else if l.per_sec > 0.0 {
            Track::ms_of(need / l.per_sec)
        } else {
            i64::MAX / 2
        };
        let back = (since + climb).min(reset);
        (now < back).then(|| {
            let line = format!(
                "the week's line climbs {} % a day to 100 % at {}",
                GateRun::tenth(l.per_day()),
                w.said(reset, "%a %H:%M")
            );
            let words = format!(
                "{WAITS}{} % of the week is used; {line}.{} Room about {}.",
                GateRun::num(Pace::r1(used)),
                if known {
                    GateRun::needs(cost, running)
                } else {
                    " The builds' costs are not known.".into()
                },
                GateRun::when(w, back, now)
            );
            (words, Some(back))
        })
    }

    fn calendar_words(
        w: &World,
        g: &Gate,
        rows: &[Row],
        WeekAt { used, reset, now }: WeekAt,
        points: f64,
        need: (f64, f64),
        over: &Path,
    ) -> Option<(String, Option<i64>)> {
        let (_, drop) = Pause::watch(w, g, rows, used, reset, now, points);
        let (cost, running) = if g.resume { (0.0, 0.0) } else { need };
        let gt = Pause::of(g, used, reset, now, points, drop, cost + running);
        if !gt.waits {
            return None;
        }
        let slack = (if points != 0.0 {
            format!(", {points:.0} % allowed")
        } else {
            String::new()
        }) + &(if drop != 0.0 {
            format!(", {:.0} % to go on after a pause", points - drop)
        } else {
            String::new()
        });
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
        let file = w.json(&w.state("gate.json"));
        let g = Gate::read(file.as_ref());
        let lane = GateRun::lane(rest);
        if g.mode == Mode::Line && lane.is_empty() && !GateRun::has_figures(rest) {
            return None;
        }
        let answer = GateRun::answer(w, rest, now, false, (file.as_ref(), &g));
        if g.mode == Mode::Line {
            let wait = answer
                .as_ref()
                .and_then(|(_, back, reset)| back.map(|b| (*reset, b)));
            Pause::hold(w, LineAsk::settle(w, lane, wait, now), now);
            return answer.map(|(words, ..)| words);
        }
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
        let none = file.is_none_or(|v| v.as_object().is_none_or(|o| o.is_empty()));
        let points = if none {
            given.unwrap_or(g.points)
        } else {
            g.points
        };
        let over = w.state("gate-override");
        let (mode, need) = (g.mode, (cost, running));
        if mode == Mode::Whole {
            return None;
        }
        let free =
            mode == Mode::Workdays || mode == Mode::Share || mode.is_auto() || mode == Mode::Line;
        if !free
            && std::fs::read_to_string(&over).is_ok_and(|t| t.trim() == w.said(now, "%Y-%m-%d"))
        {
            return None;
        }
        let rows = Logs::new(w).since(now - WEEK);
        let week = Reading::week_now(w, now, &rows);
        if mode == Mode::Workdays || mode == Mode::Share {
            let (used, reset) = week?;
            let work = (mode == Mode::Workdays).then(|| Workday::now(w, now));
            let keep = Workday::kept(g, mode, now, reset, work, &w.tz);
            return (used + cost + running > 100.0 - keep).then(|| {
                (
                    format!(
                        "{WAITS}{} % of the week is used; {} % is kept for your own work.{}",
                        GateRun::num(Pace::r1(used)),
                        GateRun::num(keep),
                        GateRun::needs(cost, running)
                    ),
                    None,
                    reset,
                )
            });
        }
        let week = week?;
        let said = match mode {
            Mode::Auto | Mode::AutoDaily => {
                GateRun::builds_words(w, g, &rows, week, now, need, None)
            }
            Mode::Budget | Mode::Rate => {
                GateRun::builds_words(w, g, &rows, week, now, need, Some(&over))
            }
            Mode::Line => GateRun::line_words(w, rest, week, now, need),
            _ => {
                let (used, reset) = week;
                GateRun::calendar_words(
                    w,
                    g,
                    &rows,
                    WeekAt { used, reset, now },
                    points,
                    need,
                    &over,
                )
            }
        };
        said.map(|(words, back)| (words, back, week.1))
    }
}
