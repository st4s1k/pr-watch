use super::credit::{self, Credit};
use super::followline::FollowLine;
use super::gateheld::{GateHeld, GatePause};
use super::gaterule::{Gate, Mode};
use super::holds::iso;
use super::series::{self, WeekSeries};
use super::sources::{Pool, Step};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::cmds::usage::chatroom::ChatRoom;
use crate::cmds::usage::figures::Figures as Line;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const WEEK: i64 = 7 * 24 * 3600;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PaceLine {
    pub from: String,
    pub to: String,
    pub now: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Usage {
    pub line: Result<Line, String>,
    pub gate: Gate,
    pub held: Option<GatePause>,
    pub week_unit: Option<f64>,
    pub window_unit: Option<f64>,
    pub pace_line: Option<PaceLine>,
    pub keep: Option<f64>,
    pub series: Result<Option<WeekSeries>, String>,
    pub credit: Result<Option<Credit>, String>,
    pub chart: Value,
    #[serde(default)]
    pub follow: Option<[f64; 2]>,
    #[serde(default)]
    pub room: Option<[f64; 2]>,
    #[serde(default)]
    pub pools: BTreeMap<String, GatePause>,
    #[serde(default)]
    pub pool: Option<Pool>,
}

impl Default for Usage {
    fn default() -> Usage {
        Usage {
            line: Err("not read".into()),
            gate: Gate::default(),
            held: None,
            week_unit: None,
            window_unit: None,
            pace_line: None,
            keep: None,
            series: Ok(None),
            credit: Ok(None),
            chart: Value::Null,
            follow: None,
            room: None,
            pools: BTreeMap::new(),
            pool: None,
        }
    }
}

impl Usage {
    pub fn line(&self) -> Option<&Line> {
        self.line.as_ref().ok()
    }

    pub fn used(&self) -> Option<f64> {
        self.line().map(|l| l.week_used.unwrap_or(l.week))
    }

    pub fn series(&self) -> Option<&WeekSeries> {
        self.series.as_ref().ok()?.as_ref()
    }

    pub fn week_from(&self) -> Option<i64> {
        iso(&self.pace_line.as_ref()?.from).map(jiff::Timestamp::as_second)
    }

    #[must_use]
    pub fn paced(self, pace: Option<(i64, i64)>, now: &Zoned) -> Usage {
        let tz = now.time_zone();
        let calendar = self.gate.follow_line && self.gate.mode == Mode::Calendar;
        let keep = self
            .line()
            .and_then(|l| l.reserve)
            .filter(|_| self.gate.mode == Mode::Workdays)
            .map(|r| r.kept);
        let follow = pace
            .filter(|_| calendar)
            .zip(self.series())
            .and_then(|((from, to), s)| {
                FollowLine {
                    from,
                    to,
                    now: now.timestamp().as_second(),
                }
                .anchor(tz, &s.points)
            });
        let room = pace
            .filter(|_| calendar)
            .zip(self.used())
            .map(|((_, to), used)| {
                let (at, reset) = (now.timestamp().as_millisecond(), to * 1000);
                let (l, _, room) = ChatRoom::room(used, at, reset, tz);
                [l.y0, room]
            });
        Usage {
            pace_line: pace.map(|(from, to)| PaceLine {
                from: written(from, tz),
                to: written(to, tz),
                now: written(now.timestamp().as_second(), tz),
            }),
            keep,
            follow,
            room,
            ..self
        }
    }

    pub fn unread(&self) -> Vec<String> {
        self.unread_for(crate::session::masters::Masters::ALL)
    }

    pub fn unread_for(&self, on: crate::session::masters::Masters) -> Vec<String> {
        let mut out = Vec::new();
        if on.is_on(Step::Subscription) {
            out.extend(self.line.as_ref().err().map(|why| format!("Usage: {why}")));
            out.extend(
                self.series
                    .as_ref()
                    .err()
                    .map(|why| format!("Usage: {why}")),
            );
        }
        if Step::ALL
            .into_iter()
            .any(|step| step.paced() && on.is_on(step))
        {
            out.extend(self.gate.bad.values().map(|why| format!("Usage: {why}")));
        }
        if on.is_on(Step::Api) {
            out.extend(
                self.credit
                    .as_ref()
                    .err()
                    .map(|why| format!("Usage: {why}")),
            );
        }
        out
    }
}

fn written(at: i64, tz: &TimeZone) -> String {
    Timestamp::from_second(at).map_or(String::new(), |t| {
        t.to_zoned(tz.clone())
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string()
    })
}

fn moment(v: &Value) -> Option<i64> {
    iso(v.as_str()?).map(jiff::Timestamp::as_second)
}

fn pace_line(cal: &Value, now: &Zoned) -> Option<(i64, i64)> {
    let (reset, at) = (moment(&cal["week_reset"])?, now.timestamp().as_second());
    let mut to = reset;
    while to <= at {
        to += WEEK;
    }
    while to - WEEK > at {
        to -= WEEK;
    }
    Some((to - WEEK, to))
}

fn unit(cal: &Value, key: &str) -> Option<f64> {
    cal[key].as_f64().filter(|p| *p > 0.0).map(|p| p / 1e6)
}

fn gate(kept: &mut Kept, path: &Path) -> Gate {
    let text = match kept.there(path, "state/gate.json") {
        Ok(Some(text)) => text,
        Ok(None) => return Gate::default(),
        Err(e) => {
            let mut gate = Gate::default();
            gate.bad.insert("gate.json".into(), e.to_string());
            return gate;
        }
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(rule) => Gate::read(Some(&rule)),
        Err(e) => {
            let mut gate = Gate::default();
            gate.bad.insert(
                "gate.json".into(),
                format!("state/gate.json is not JSON: {e}"),
            );
            gate
        }
    }
}

fn pools(kept: &mut Kept, path: &Path, now: &Zoned) -> BTreeMap<String, GatePause> {
    kept.json(path)
        .and_then(|v| v.as_object().cloned())
        .map(|held| {
            held.into_iter()
                .filter(|(word, _)| Step::parse(word).is_some())
                .filter_map(|(word, v)| Some((word, GateHeld::pause(&v, now)?)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn read(kept: &mut Kept, tools: &Path, now: &Zoned) -> Usage {
    read_at(
        kept,
        tools,
        now,
        &DevHome::of(tools).join("state/gate.json"),
    )
}

pub fn read_at(kept: &mut Kept, tools: &Path, now: &Zoned, gate_file: &Path) -> Usage {
    let line = match kept.read(&DevHome::of(tools).join("state/.progress-usage")) {
        Some(text) => serde_json::from_str::<Result<Line, String>>(&text)
            .unwrap_or_else(|_| Err("state/.progress-usage is not the usage figures yet: prw-dev run usage --figures has not run".into())),
        None => Err("no usage line yet: prw-dev run usage --figures has not answered".into()),
    };
    let gate = gate(kept, gate_file);
    let held = kept
        .json(&DevHome::of(tools).join("state/gate-held.json"))
        .and_then(|h| GateHeld::pause(&h, now));
    let cal = kept
        .json(&DevHome::of(tools).join("usage/usage-calibration.json"))
        .unwrap_or(Value::Null);
    let mut line = line;
    if let Ok(ref mut l) = line {
        if !l.no_window && l.window.is_some() && l.window_reset_at.is_none() {
            l.window_reset_at = moment(&cal["window_reset"])
                .map(|s| s * 1000)
                .filter(|&r| r > now.timestamp().as_millisecond());
        }
    }
    let pace = pace_line(&cal, now);
    let series = series::read(kept, tools).map_err(|why| why.to_string());
    let pools = pools(kept, &DevHome::of(tools).join("state/gate-pools.json"), now);
    let no_window = line.as_ref().is_ok_and(|l| l.no_window);
    Usage {
        line,
        held,
        week_unit: unit(&cal, "week_per_pct"),
        window_unit: unit(&cal, "window_per_pct").filter(|_| !no_window),
        series,
        credit: credit::read(
            kept,
            &DevHome::of(tools).join("state"),
            pace.map_or(now.timestamp().as_second() - WEEK, |(from, _)| from),
        )
        .map_err(|why| why.to_string()),
        pools,
        gate,
        ..Usage::default()
    }
    .paced(pace, now)
}
