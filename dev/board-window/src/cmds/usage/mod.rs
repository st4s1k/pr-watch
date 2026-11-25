// `prw-dev run usage` (the item "The devboard's usage figures and its own eight commands run in Rust", parts 3 to 6): the plain
// run's lines in words (report.rs, with sessions.rs for its biggest sessions), `--series` (the week every 15 minutes as JSON,
// for the devboard's chart), `--figures` (the Usage card and /progress), `--gate` (a build waits or not, gate.rs), `--session`,
// `--since` and `--calibrate`. They write their files with a temp file and a rename (usage/usage-*.json, state/usage-refill.json,
// gate-held.json, gate-line.json, gate-pieces.json), so two runs at once take turns. Its parts: plan.rs (Anthropic's numbers), logs.rs (the
// session logs), week.rs (the week's figure) with real.rs (the live numbers), falls.rs (a reset's fall inside the week),
// extra.rs (the account's extra usage), series.rs (the points) with runners.rs (which logs are the runners'), figures.rs (the figures) with look.rs (the gate's
// look), pause.rs (the pause line's gate), builds.rs (the builds' own look), lines.rs (the builds' own line and the week's), lineask.rs (each runner's ask in the line mode), pieces.rs
// (auto (daily)'s pieces), workday.rs (your learned work day) and chatroom.rs (the dev chat's room on each prompt).
mod builds;
pub mod chatroom;
mod extra;
mod falls;
pub mod figures;
pub mod gate;
mod lineask;
pub(crate) mod lines;
pub(crate) mod logs;
mod look;
mod pause;
mod pieces;
pub mod plan;
mod real;
mod report;
mod runners;
mod series;
mod sessions;
mod week;
mod workday;

use self::falls::Falls;
use self::figures::Figures;
use self::gate::GateRun;
use self::logs::{Logs, Row};
use self::report::Report;
use self::series::Series;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SECOND: i64 = 1000; // a moment and a span are ms
pub const MINUTE: i64 = 60 * SECOND;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
pub const WEEK: i64 = 7 * DAY;

/// What the series and the figures read: the tools folder (usage/, state/, sessions/), Claude Code's folder, this Mac's time zone and
/// Anthropic's numbers (null: no login; an error: the call failed)
pub struct World {
    pub tools: PathBuf,
    pub claude: PathBuf,
    pub tz: TimeZone,
    pub fetch: Box<dyn Fn() -> Result<Value, Error>>,
    /// The plan's type from Claude Code's login ("ultra"); none when it does not say. Asked only on a live fetch
    pub kind: Box<dyn Fn() -> Option<String>>,
}

impl World {
    /// The real world. PRW_PLAN, a file with Anthropic's answer (a test of the binary), stands in for Anthropic as PRW_NOW
    /// stands in for the clock: no file there means no login
    pub fn real(tools: &Path) -> World {
        let fetch: Box<dyn Fn() -> Result<Value, Error>> = match std::env::var_os("PRW_PLAN") {
            Some(file) => Box::new(move || {
                Ok(std::fs::read_to_string(&file)
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or(Value::Null))
            }),
            None => Box::new(plan::Login::fetch),
        };
        let kind: Box<dyn Fn() -> Option<String>> = match std::env::var_os("PRW_PLAN") {
            Some(_) => Box::new(|| {
                std::env::var("PRW_PLAN_TYPE")
                    .ok()
                    .filter(|k| !k.is_empty())
            }),
            None => Box::new(plan::Login::kind),
        };
        World {
            tools: tools.to_path_buf(),
            claude: crate::cmds::files::claude_dir(),
            tz: TimeZone::system(),
            fetch,
            kind,
        }
    }

    /// A file of usage/
    pub fn usage(&self, name: &str) -> PathBuf {
        DevHome::of(&self.tools).join("usage").join(name)
    }

    /// A file of state/
    pub fn state(&self, name: &str) -> PathBuf {
        DevHome::of(&self.tools).join("state").join(name)
    }

    /// Claude Code's session logs
    pub fn projects(&self) -> PathBuf {
        self.claude.join("projects")
    }

    /// The JSON in a file; none when it is not there or not JSON
    pub fn json(&self, path: &Path) -> Option<Value> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    /// A moment from ISO words (this Mac's time when they name no zone), in ms
    pub fn moment(&self, text: &str) -> Option<i64> {
        crate::clock::Clock::iso(text, &self.tz)
    }

    /// A file written whole: its own temp file, then a rename (the node run and this one may write at once)
    pub fn put(&self, path: &Path, value: &Value) {
        let tmp = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        let _ = crate::cmds::files::put(path, &tmp, &value.to_string());
    }

    /// A moment as ISO words in UTC, its fraction (six digits) only when there is one
    pub fn iso(ms: i64) -> String {
        let at = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
        let whole = at.strftime("%Y-%m-%dT%H:%M:%S");
        if ms.rem_euclid(1000) == 0 {
            format!("{whole}+00:00")
        } else {
            format!("{whole}.{:03}000+00:00", ms.rem_euclid(1000))
        }
    }

    /// A time as the pace words say it, this Mac's time: "Thu 14:20"
    pub fn said(&self, at: i64, pattern: &str) -> String {
        Timestamp::from_millisecond(at)
            .map(|t| t.to_zoned(self.tz.clone()).strftime(pattern).to_string())
            .unwrap_or_default()
    }

    /// `usage --series` as the text it prints: the JSON, or `{}` with no figure to draw
    pub fn series_text(&self, now: i64) -> String {
        Series::read(self, now)
            .unwrap_or_else(|| json!({}))
            .to_string()
    }

    /// `usage --figures` as the text it prints: the JSON of the figures, `{"Ok": ...}`, or why not, `{"Err": "..."}`
    pub fn figures_text(&self, now: i64) -> String {
        serde_json::to_string(&Figures::read(self, now))
            .unwrap_or_else(|e| json!({"Err": e.to_string()}).to_string())
    }

    /// `usage` with no arguments as the text it prints: the units, the week in words, per day, the biggest sessions, the builds' share
    pub fn report_text(&self, now: i64) -> String {
        Report::text(self, now)
    }

    /// `usage --session SID..`: the units of those sessions alone (queue.log's cost per session)
    fn session(&self, sids: &[String]) -> String {
        let rows = Logs::new(self).sessions(sids);
        format!(
            "{:.2} M units ({} replies)",
            Row::sum(&rows, |_| true) / 1e6,
            rows.len()
        )
    }

    /// `usage --since ISO`: all use on this Mac since a moment, every session
    fn since(&self, at: Option<&String>) -> Result<String, Error> {
        let (text, at) = at
            .and_then(|t| self.moment(t).map(|at| (t, at)))
            .ok_or_else(|| Error::Usage("usage: prw-dev run usage --since ISO".into()))?;
        let rows = Logs::new(self).since(at);
        Ok(format!(
            "{:.2} M units since {text} ({} replies)",
            Row::sum(&rows, |_| true) / 1e6,
            rows.len()
        ))
    }

    /// `usage --calibrate W F WEEK_RESET WINDOW_RESET`: what /usage says now, W % of the week and F % of the 5 h window, and when
    /// each resets; later runs estimate both from it
    fn calibrate(&self, rest: &[String], now: i64) -> Result<String, Error> {
        let wrong = || {
            Error::Usage(
                "usage: prw-dev run usage --calibrate W F WEEK_RESET WINDOW_RESET (ISO times)"
                    .into(),
            )
        };
        let [week, window, week_reset, window_reset] = rest else {
            return Err(wrong());
        };
        let (Ok(week), Ok(window), Some(week_reset), Some(window_reset)) = (
            week.parse::<f64>(),
            window.parse::<f64>(),
            self.moment(week_reset),
            self.moment(window_reset),
        ) else {
            return Err(wrong());
        };
        if week == 0.0 || window == 0.0 {
            return Err(Error::Refused("--calibrate: 0 % cannot calibrate".into()));
        }
        let rows = Logs::new(self).since(now - 8 * DAY);
        let week_units = Row::sum(&rows, |r| r.at >= week_reset - WEEK);
        let back = Falls::read(self, week_reset).back(); // the points this week's falls gave back were used too
        let window_units = Row::sum(&rows, |r| r.at >= window_reset - 5 * HOUR);
        let (week_per, window_per) = (week_units / (week + back), window_units / window);
        self.put(&self.usage("usage-calibration.json"), &json!({"at": World::iso(now), "week_reset": World::iso(week_reset), "window_reset": World::iso(window_reset), "week_per_pct": week_per, "window_per_pct": window_per}));
        Ok(format!(
            "calibrated: 1 % of the week = {:.2} M units, 1 % of a 5 h window = {:.2} M units",
            week_per / 1e6,
            window_per / 1e6
        ))
    }

    /// `usage <args>` as the text it prints, by its form; a wait of `--gate` is `Error::Waits` (its words start with `gate::WAITS`)
    pub fn text(&self, args: &[String], now: i64) -> Result<String, Error> {
        let Some((form, rest)) = args.split_first() else {
            return Ok(self.report_text(now));
        };
        match form.as_str() {
            "--series" => Ok(self.series_text(now)),
            "--figures" => Ok(self.figures_text(now)),
            "--gate" => GateRun::words(self, rest, now).map_or(Ok(String::new()), |why| Err(Error::Waits(why))),
            "--session" => Ok(self.session(rest)),
            "--since" => self.since(rest.first()),
            "--calibrate" => self.calibrate(rest, now),
            _ => Err(Error::Usage("usage: prw-dev run usage [--series | --figures | --gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --calibrate W F WEEK_RESET WINDOW_RESET]".into())),
        }
    }

    /// `prw-dev run usage <args>`
    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        World::real(tools).text(args, Timestamp::now().as_millisecond())
    }
}
