// The Usage card's numbers, typed (the read in Rust, part 12; it was devboard/hooks/reader/usage.ts):
// the usage figures (the 5-hour window, the week, the pace, the builds' own use; cmds/usage/figures.rs, kept
// whole by slow.rs as JSON in state/.progress-usage), the gate's rule (gate.json; gaterule.rs), a wait that holds (gate-held.json), the M units in 1 % of the
// week and of the window (usage/usage-calibration.json), the pace line from there (the week's start and end; a reset
// inside the week never moves them), your learned work day (usage/usage-workday.json), auto (daily)'s pieces
// (gate-pieces.json) and the week hour by hour (series.rs). What cannot be read is a reason in red where the figure would
// be, and counted in the header; a number it cannot read is never 0. The chart's own numbers (usage.chart) are made by the window from these (chart.rs).
use super::credit::{self, Credit};
use super::gateheld::{GateHeld, GatePause};
use super::gaterule::{Gate, Mode};
use super::holds::iso;
use super::series::{self, WeekSeries};
use super::Kept;
use crate::clock::Clock;
use crate::cmds::devhome::DevHome;
use crate::cmds::usage::figures::Figures as Line;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// A week, in seconds
const WEEK: i64 = 7 * 24 * 3600;
/// The same weekly reset, give or take its seconds: Anthropic's time moves a little between readings (usage.ts sameReset)
const SAME_RESET: i64 = 3600;
/// Your usual end of day, hours, until the work day has been learned
const DAY_END: f64 = 18.0;
/// The learned work day's share, % of the week, until it has been learned
pub const KEEP_DAY: f64 = 8.0;

/// The pace line: where it starts and ends, and the time of the read, each as the runners write a time ("2026-10-26T07:00:00")
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PaceLine {
    pub from: String,
    pub to: String,
    pub now: String,
}

/// One piece of auto (daily)'s line the gate kept: its start, the use there and its slope in % a day
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Piece {
    pub at: String,
    pub y0: f64,
    pub per_day: f64,
}

/// Usage against the gate
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Usage {
    pub line: Result<Line, String>,
    pub gate: Gate,
    /// The gate holds the builds now (state/gate-held.json, written by the gate)
    pub held: Option<GatePause>,
    /// M units in 1 % of the week and of the 5-hour window; none when not calibrated
    pub week_unit: Option<f64>,
    pub window_unit: Option<f64>,
    pub pace_line: Option<PaceLine>,
    /// Your usual end of day, hours, as learned
    pub day_end: Option<f64>,
    /// Your learned work day, % of the week
    pub auto_day: Option<f64>,
    /// Your learned weekend day, % of the week
    pub auto_weekend: Option<f64>,
    /// The share kept for you, % of the week: workdays and auto (daily) from the work days left (none while they are not known),
    /// share from its number
    pub keep: Option<f64>,
    pub pieces: Vec<Piece>,
    pub series: Result<Option<WeekSeries>, String>,
    /// The API credit's dollars this week and since it went on (state/api-credit.json)
    pub credit: Result<Option<Credit>, String>,
    /// The chart's own numbers (room, steps, plan, days), made by the window from the rest (chart.rs)
    pub chart: Value,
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
            day_end: None,
            auto_day: None,
            auto_weekend: None,
            keep: None,
            pieces: vec![],
            series: Ok(None),
            credit: Ok(None),
            chart: Value::Null,
        }
    }
}

impl Usage {
    /// The usage line, when it was read
    pub fn line(&self) -> Option<&Line> {
        self.line.as_ref().ok()
    }

    /// The week used, with its tenths when the line says them
    pub fn used(&self) -> Option<f64> {
        self.line().map(|l| l.week_used.unwrap_or(l.week))
    }

    /// The builds' own use so far, % of the week: a day's line says it from the day's start on, so the start is added
    pub fn builds(&self) -> Option<f64> {
        let line = self.line()?;
        let day = if self.gate.mode.day_line() {
            line.from.unwrap_or(0.0)
        } else {
            0.0
        };
        line.builds.map(|b| b + day)
    }

    /// A day's line (rate, auto daily): the builds' use at the day's start
    pub fn rate_from(&self) -> Option<f64> {
        self.line()?.from.filter(|_| self.gate.mode.day_line())
    }

    /// A day's line: what the builds may use today, from the day's start
    pub fn allowed(&self) -> Option<f64> {
        self.line()?.allowed.filter(|_| self.gate.mode.day_line())
    }

    /// Auto (daily): the builds' rate now, % a day
    pub fn day_rate(&self) -> Option<f64> {
        self.line()?
            .day_rate
            .filter(|_| self.gate.mode == Mode::AutoDaily)
    }

    /// The budget the gate holds, while budget is the choice
    pub fn budget(&self) -> Option<f64> {
        (self.gate.mode == Mode::Budget).then_some(self.gate.budget)
    }

    /// The week hour by hour, when it was read
    pub fn series(&self) -> Option<&WeekSeries> {
        self.series.as_ref().ok()?.as_ref()
    }

    /// Where the week starts, seconds since 1970: the pace line's start; none with no calibration
    pub fn week_from(&self) -> Option<i64> {
        iso(&self.pace_line.as_ref()?.from).map(|t| t.as_second())
    }

    /// The lines for the header's "N not read": the usage line, each number of gate.json and the series that could not be read
    pub fn unread(&self) -> Vec<String> {
        let line = self.line.as_ref().err().into_iter();
        let gate = self.gate.bad.values();
        let series = self.series.as_ref().err().into_iter();
        let credit = self.credit.as_ref().err().into_iter();
        line.chain(gate)
            .chain(series)
            .chain(credit)
            .map(|why| format!("Usage: {why}"))
            .collect()
    }
}

/// A time as the runners write it, in `tz`: "2026-10-26T07:00:00"
fn written(at: i64, tz: &TimeZone) -> String {
    Timestamp::from_second(at).map_or(String::new(), |t| {
        t.to_zoned(tz.clone())
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string()
    })
}

/// A time a file says, in seconds since 1970
fn moment(v: &Value) -> Option<i64> {
    iso(v.as_str()?).map(|t| t.as_second())
}

/// The pace line: where it starts (the week's start) and where it ends (the week's reset, from the
/// calibration moved on in whole weeks); none with no calibration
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

/// Auto (daily)'s pieces of this week (state/gate-pieces.json, usage/pieces.ts), each slope in % a day; none of another week
fn pieces(kept: &mut Kept, tools: &Path, line: (i64, i64)) -> Vec<Piece> {
    let Some(file) = kept.json(&DevHome::of(&tools).join("state/gate-pieces.json")) else {
        return vec![];
    };
    let (Some(week), Some(list)) = (moment(&file["week_reset"]), file["pieces"].as_array()) else {
        return vec![];
    };
    if (week - line.1).abs() >= SAME_RESET {
        return vec![];
    }
    list.iter()
        .filter_map(|p| {
            Some(Piece {
                at: p["at"]
                    .as_str()
                    .filter(|_| moment(&p["at"]).is_some())?
                    .to_string(),
                y0: p["y0"].as_f64()?,
                per_day: p["per_sec"].as_f64()? * 86400.0,
            })
        })
        .collect()
}

/// M units in 1 % of the week or the window, none when not calibrated
fn unit(cal: &Value, key: &str) -> Option<f64> {
    cal[key].as_f64().filter(|p| *p > 0.0).map(|p| p / 1e6)
}

/// gate.json: its rule, and why when it is not JSON
fn gate(kept: &mut Kept, path: &Path) -> Gate {
    let Some(text) = kept.read(path) else {
        let mut gate = Gate::default();
        if path.exists() {
            gate.bad
                .insert("gate.json".into(), "state/gate.json cannot be read".into());
        }
        return gate;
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

/// The usage of the files in `tools`/state and `tools`/usage, at `now`
pub fn read(kept: &mut Kept, tools: &Path, now: &Zoned) -> Usage {
    read_at(
        kept,
        tools,
        now,
        &DevHome::of(&tools).join("state/gate.json"),
    )
}

/// The same with the gate's rule in the file `gate` (a check of a state)
pub fn read_at(kept: &mut Kept, tools: &Path, now: &Zoned, gate_file: &Path) -> Usage {
    let line = match kept.read(&DevHome::of(&tools).join("state/.progress-usage")) {
        Some(text) => serde_json::from_str::<Result<Line, String>>(&text)
            .unwrap_or_else(|_| Err("state/.progress-usage is not the usage figures yet: prw-dev run usage --figures has not run".into())),
        None => Err("no usage line yet: prw-dev run usage --figures has not answered".into()),
    };
    let gate = gate(kept, gate_file);
    let tz = now.time_zone();
    let held = kept
        .json(&DevHome::of(&tools).join("state/gate-held.json"))
        .and_then(|h| GateHeld::pause(&h, now));
    let cal = kept
        .json(&DevHome::of(&tools).join("usage/usage-calibration.json"))
        .unwrap_or(Value::Null);
    let pace = pace_line(&cal, now);
    let work = kept
        .json(&DevHome::of(&tools).join("usage/usage-workday.json"))
        .unwrap_or(Value::Null);
    let day_end = work["end"].as_f64();
    let daily = gate.mode == Mode::AutoDaily;
    let auto_day = line
        .as_ref()
        .ok()
        .and_then(|l| l.day)
        .filter(|_| daily)
        .or(work["day"].as_f64());
    let auto_weekend = work["weekend"].as_f64();
    let keep = match gate.mode {
        Mode::Share => Some(gate.keep),
        Mode::Workdays | Mode::AutoDaily => {
            let (day, weekend) = if daily {
                (
                    auto_day.unwrap_or(KEEP_DAY),
                    Some(auto_weekend.unwrap_or(KEEP_DAY)),
                )
            } else {
                (gate.keep_day, None)
            };
            // the days left count from the pace line's end: none without one (not calibrated), and then no share is kept
            pace.and_then(|(_, to)| {
                Clock::kept_left(
                    now.timestamp().as_millisecond(),
                    to * 1000,
                    day_end.unwrap_or(DAY_END),
                    day,
                    weekend,
                    if daily { 100.0 - gate.floor } else { 100.0 },
                    tz,
                )
            })
        }
        _ => None,
    };
    let no_window = line.as_ref().is_ok_and(|l| l.no_window); // a plan with no 5 h window: no price in its minutes
    Usage {
        line,
        held,
        week_unit: unit(&cal, "week_per_pct"),
        window_unit: unit(&cal, "window_per_pct").filter(|_| !no_window),
        pace_line: pace.map(|(from, to)| PaceLine {
            from: written(from, tz),
            to: written(to, tz),
            now: written(now.timestamp().as_second(), tz),
        }),
        day_end,
        auto_day,
        auto_weekend,
        keep,
        pieces: pace
            .filter(|_| daily || gate.from_now())
            .map_or(vec![], |line| pieces(kept, tools, line)),
        series: series::read(kept, tools).map_err(|why| why.to_string()),
        credit: credit::read(
            kept,
            &DevHome::of(&tools).join("state"),
            pace.map_or(now.timestamp().as_second() - WEEK, |(from, _)| from),
        )
        .map_err(|why| why.to_string()),
        chart: Value::Null,
        gate,
    }
}
