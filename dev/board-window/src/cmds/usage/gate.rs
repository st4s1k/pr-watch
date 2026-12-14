use super::chatroom::ChatRoom;
use super::look::Pace;
use super::paceweek::PaceWeek;
use super::pause::{Judged, Pause};
use super::week::WeekAt;
use super::workday::{Reserve, Workday};
use super::World;
use crate::reader::gaterule::{Gate, Mode};
use crate::reader::sources::Step;
use crate::Error;
use serde_json::Value;
use std::path::Path;

pub const WAITS: &str = "Build waits for room: ";

pub struct GateRun;

#[derive(Clone)]
struct Wait {
    words: String,
    back: Option<i64>,
    reset: i64,
}

struct Ask<'a> {
    w: &'a World,
    g: &'a Gate,
    week: &'a PaceWeek,
    now: i64,
    points: f64,
    label: Option<&'static str>,
    claude: bool,
    over: &'a Path,
}

impl Ask<'_> {
    fn who(&self) -> String {
        self.label.map_or(String::new(), |l| format!("{l}: "))
    }

    fn answer(&self, need: (f64, f64)) -> Option<Wait> {
        let reset = self.week.reset;
        if let Some(rest) = self.week.rest {
            return Some(Wait {
                words: format!(
                    "{} is at 0 % until {}.",
                    self.label.unwrap_or_default(),
                    GateRun::when(self.w, rest, self.now)
                ),
                back: Some(rest),
                reset,
            });
        }
        if self.g.mode == Mode::Workdays {
            return self.workdays(need);
        }
        self.calendar(need)
            .map(|(words, back)| Wait { words, back, reset })
    }

    fn workdays(&self, (cost, running): (f64, f64)) -> Option<Wait> {
        let PaceWeek { used, reset, .. } = *self.week;
        let (w, now) = (self.w, self.now);
        let r = if self.claude {
            Reserve::now(w, &self.week.rows, used, reset, now, self.g)
        } else {
            let end = Workday::now(w, now).end;
            Reserve::pool(now, reset, self.g.keep_day, end, &w.tz)
        };
        let (kept, said) = (r.kept, r.words());
        (used + cost + running > 100.0 - kept).then(|| Wait {
            words: format!(
                "{}{} % of the week is used; {said}.{}",
                self.who(),
                GateRun::num(Pace::r1(used)),
                GateRun::needs(cost, running)
            ),
            back: None,
            reset,
        })
    }

    fn calendar(&self, need: (f64, f64)) -> Option<(String, Option<i64>)> {
        let PaceWeek { used, reset, .. } = *self.week;
        let (w, g, now, points) = (self.w, self.g, self.now, self.points);
        let at = WeekAt { used, reset, now };
        let (_, drop) = Pause::watch(w, g, &self.week.walk, reset, points);
        let (cost, running) = if g.resume { (0.0, 0.0) } else { need };
        let follow = Pause::anchor(w, g, &self.week.walk, reset, now);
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
            "{}{used:.1} % of the week is used, the calendar is at {:.1} % ({}{slack}).{}{}",
            self.who(),
            gt.calendar,
            Pace::side(used, gt.calendar),
            GateRun::needs(cost, running),
            GateRun::ends(w, gt.back, gt.opens, now, self.over)
        );
        Some((words, gt.back))
    }
}

impl GateRun {
    fn args(rest: &[String]) -> (Option<f64>, f64, f64) {
        let (mut cost, mut running, mut bare) = (0.0, 0.0, Vec::new());
        let mut i = 0;
        while i < rest.len() {
            let word = rest[i].as_str();
            if word == "--lane" || word == "--pool" {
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

    fn pools(rest: &[String]) -> Option<Vec<Step>> {
        let at = rest.iter().position(|word| word == "--pool")?;
        let steps: Vec<Step> = rest
            .get(at + 1)?
            .split(',')
            .filter_map(Step::parse)
            .filter(Step::paced)
            .collect();
        (!steps.is_empty()).then_some(steps)
    }

    fn num(x: f64) -> String {
        ((x * 1e4).round() / 1e4 + 0.0).to_string()
    }

    pub fn whole(x: f64) -> String {
        format!("{:.0}", x + 0.0).replace("-0", "0")
    }

    pub fn figures(why: &str) -> String {
        let rest = why.trim().strip_prefix(WAITS).unwrap_or(why.trim());
        let rest = rest.strip_prefix("Claude subscription: ").unwrap_or(rest);
        let head = rest.split_once(" (").map_or(rest, |(before, _)| before);
        let head = head.split_once(". ").map_or(head, |(before, _)| before);
        head.trim().trim_end_matches('.').to_string()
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

    fn week(w: &World, pool: Step, now: i64) -> Option<PaceWeek> {
        match pool {
            Step::Agy(which, _) => PaceWeek::pool(w, which, now),
            _ => PaceWeek::claude(w, now),
        }
    }

    fn points(rest: &[String], file: Option<&Value>, g: &Gate, now: i64) -> f64 {
        let none = file.is_none_or(|v| v.as_object().is_none_or(serde_json::Map::is_empty));
        let given = GateRun::args(rest).0;
        if none {
            given.unwrap_or_else(|| crate::spend::effective_points(g, now))
        } else {
            crate::spend::effective_points(g, now)
        }
    }

    pub fn words(w: &World, rest: &[String], now: i64) -> Result<String, Error> {
        crate::spend::tick(&w.tools, now);
        let file = w.json(&w.state("gate.json"));
        let g = Gate::read(file.as_ref());
        let named = GateRun::pools(rest);
        let pools = named.clone().unwrap_or_else(|| vec![Step::Subscription]);
        let open = |pool: Step| Ok(named.as_ref().map_or(String::new(), |_| pool.text()));
        let over = w.state("gate-override");
        let lifted = g.mode == Mode::Calendar
            && std::fs::read_to_string(&over).is_ok_and(|t| t.trim() == w.said(now, "%Y-%m-%d"));
        if g.mode == Mode::Whole || lifted {
            Pause::hold(w, None, now);
            Pause::clear_pools(w);
            return open(pools[0]);
        }
        let (_, cost, running) = GateRun::args(rest);
        let points = GateRun::points(rest, file.as_ref(), &g, now);
        let mut waits = vec![];
        let mut holds = vec![];
        let mut judged: Vec<Judged> = vec![];
        for &pool in &pools {
            let claude = pool == Step::Subscription;
            let Some(week) = GateRun::week(w, pool, now) else {
                judged.push((pool, None));
                Pause::hold(w, None, now);
                Pause::pools(w, &judged, now);
                return open(pool);
            };
            let ask = Ask {
                w,
                g: &g,
                week: &week,
                now,
                points,
                label: (!claude || pools.len() > 1).then(|| pool.label()),
                claude,
                over: &over,
            };
            let need = if claude { (cost, running) } else { (0.0, 0.0) };
            let Some(answer) = ask.answer(need) else {
                judged.push((pool, None));
                Pause::hold(w, None, now);
                Pause::pools(w, &judged, now);
                return open(pool);
            };
            let hold = if need == (0.0, 0.0) {
                Some(answer.clone())
            } else {
                ask.answer((0.0, 0.0))
            };
            judged.push((pool, Some((answer.reset, answer.back))));
            holds.push(hold);
            waits.push(answer);
        }
        let held = holds
            .into_iter()
            .collect::<Option<Vec<Wait>>>()
            .and_then(|all| all.into_iter().min_by_key(|a| a.back.unwrap_or(i64::MAX)));
        Pause::hold(w, held.map(|a| (a.reset, a.back)), now);
        Pause::pools(w, &judged, now);
        waits.sort_by_key(|a| a.back.unwrap_or(i64::MAX));
        let said: Vec<&str> = waits.iter().map(|a| a.words.as_str()).collect();
        Err(Error::Waits(format!("{WAITS}{}", said.join(" "))))
    }
}
