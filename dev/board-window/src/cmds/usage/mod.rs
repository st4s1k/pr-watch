mod builds;
pub mod chatroom;
mod extra;
mod falls;
pub mod figures;
pub mod gate;
pub mod gatehook;
pub(crate) mod lines;
pub(crate) mod logs;
pub mod look;
mod pause;
pub mod plan;
mod real;
mod report;
mod runners;
mod series;
mod sessions;
pub(crate) mod week;
pub mod workday;

use self::falls::Falls;
use self::figures::Figures;
use self::gate::GateRun;
use self::logs::{Logs, Row};
use self::report::Report;
use self::series::Series;
use self::week::Reading;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SECOND: i64 = 1000;
pub const MINUTE: i64 = 60 * SECOND;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
pub const WEEK: i64 = 7 * DAY;

pub struct World {
    pub tools: PathBuf,
    pub claude: PathBuf,
    pub tz: TimeZone,
    pub fetch: Box<dyn Fn() -> Result<Value, Error>>,
    pub kind: Box<dyn Fn() -> Option<String>>,
}

impl World {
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

    pub fn usage(&self, name: &str) -> PathBuf {
        DevHome::of(&self.tools).join("usage").join(name)
    }

    pub fn state(&self, name: &str) -> PathBuf {
        DevHome::of(&self.tools).join("state").join(name)
    }

    pub fn projects(&self) -> PathBuf {
        self.claude.join("projects")
    }

    pub fn json(&self, path: &Path) -> Option<Value> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    pub fn moment(&self, text: &str) -> Option<i64> {
        crate::clock::Clock::iso(text, &self.tz)
    }

    pub fn put(&self, path: &Path, value: &Value) {
        let tmp = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        let _ = crate::cmds::files::put(path, &tmp, &value.to_string());
    }

    pub fn iso(ms: i64) -> String {
        let at = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
        let whole = at.strftime("%Y-%m-%dT%H:%M:%S");
        if ms.rem_euclid(1000) == 0 {
            format!("{whole}+00:00")
        } else {
            format!("{whole}.{:03}000+00:00", ms.rem_euclid(1000))
        }
    }

    pub fn said(&self, at: i64, pattern: &str) -> String {
        Timestamp::from_millisecond(at)
            .map(|t| t.to_zoned(self.tz.clone()).strftime(pattern).to_string())
            .unwrap_or_default()
    }

    pub fn series_text(&self, now: i64) -> String {
        Series::read(self, now)
            .unwrap_or_else(|| json!({}))
            .to_string()
    }

    pub fn figures_text(&self, now: i64) -> String {
        serde_json::to_string(&Figures::read(self, now))
            .unwrap_or_else(|e| json!({"Err": e.to_string()}).to_string())
    }

    pub fn report_text(&self, now: i64) -> String {
        Report::text(self, now)
    }

    fn session(&self, sids: &[String]) -> String {
        let rows = Logs::new(self).sessions(sids);
        format!(
            "{:.2} M units ({} replies)",
            Row::sum(&rows, |_| true) / 1e6,
            rows.len()
        )
    }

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
        let back = Falls::read(self, week_reset).back();
        let window_units = Row::sum(&rows, |r| r.at >= window_reset - 5 * HOUR);
        let (week_per, window_per) = (week_units / (week + back), window_units / window);
        self.put(&self.usage("usage-calibration.json"), &json!({"at": World::iso(now), "week_reset": World::iso(week_reset), "window_reset": World::iso(window_reset), "week_per_pct": week_per, "window_per_pct": window_per}));
        Ok(format!(
            "calibrated: 1 % of the week = {:.2} M units, 1 % of a 5 h window = {:.2} M units",
            week_per / 1e6,
            window_per / 1e6
        ))
    }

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

    pub fn week_full(&self, now: i64) -> bool {
        let rows = Logs::new(self).since(now - WEEK);
        Reading::week_now(self, now, &rows).is_some_and(|(used, _)| used >= 100.0)
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        World::real(tools).text(args, Timestamp::now().as_millisecond())
    }
}
