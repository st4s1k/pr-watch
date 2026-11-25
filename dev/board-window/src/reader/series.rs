// The week hour by hour (the read in Rust, part 12): state/.progress-series, the answer of `prw-dev run usage --series` that
// slow.rs keeps whole. Its points (x in % of the week's time, y in % of the week used), the week's falls (a reset
// inside it), where the week's last 12 h open, the seven day names, the week's start, and the builds' and PR Watch's own
// courses. Checked as devboard/hooks/reader/usage.ts seriesOf() checked it; one that fails the check is an error with its
// reason, never an empty week.
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// A reset inside the week: where, and the week's % before and after it; `estimate`: the levels are worked out, not read
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Fall {
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub before: f64,
    #[serde(default)]
    pub after: f64,
    #[serde(default)]
    pub estimate: bool,
}

/// The week's courses
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct WeekSeries {
    pub points: Vec<[f64; 2]>,
    pub opens: f64,
    pub days: Vec<String>,
    /// The week's start as the series says it: an ISO time with its offset
    pub start: String,
    pub builds: Vec<[f64; 2]>,
    pub prwatch: Vec<[f64; 2]>,
    /// Only in a week past 100 %: from that moment to now; with `extra_cap` the account's extra usage (100 plus its spend as % of the cap), else a guess (100 plus the use since as % of the use before it)
    #[serde(default)]
    pub extra: Vec<[f64; 2]>,
    /// The monthly cap in dollars when `extra` is the account's extra usage (its top is 200 %); none when it is a guess
    #[serde(default)]
    pub extra_cap: Option<f64>,
    /// This week's falls, by their x
    #[serde(default)]
    pub falls: Vec<Fall>,
}

/// A path of [x, y] points; none when it is no list (an older usage said PR Watch's use as one number)
fn path(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
                .collect()
        })
        .unwrap_or_default()
}

/// The series the file's text says, or why it is none
pub fn parse(text: &str) -> Result<WeekSeries, Error> {
    let s: Value = serde_json::from_str(text)
        .map_err(|e| Error::Unread(format!("state/.progress-series is not JSON: {e}")))?;
    let points = path(&s["points"]);
    if !s["points"].is_array() || points.is_empty() {
        return Err(Error::Unread("state/.progress-series: no points".into()));
    }
    let opens = s["opens"]
        .as_f64()
        .ok_or_else(|| Error::Unread("state/.progress-series: opens is not a number".into()))?;
    let days: Vec<String> = s["days"]
        .as_array()
        .map(|d| {
            d.iter()
                .map(|x| x.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default();
    if days.len() != 7 {
        return Err(Error::Unread(format!(
            "state/.progress-series: {} day names, not 7",
            days.len()
        )));
    }
    Ok(WeekSeries {
        points,
        opens,
        days,
        start: s["start"].as_str().unwrap_or("").to_string(),
        builds: path(&s["builds"]),
        prwatch: path(&s["prwatch"]),
        extra: path(&s["extra"]),
        extra_cap: s["extra_cap"].as_f64(),
        falls: serde_json::from_value(s["falls"].clone()).unwrap_or_default(),
    })
}

/// The week hour by hour: none while the file is not there
pub fn read(kept: &mut Kept, tools: &Path) -> Result<Option<WeekSeries>, Error> {
    let file = DevHome::of(&tools).join("state/.progress-series");
    match kept.read(&file) {
        Some(text) => parse(&text).map(Some),
        None if file.exists() => Err(Error::Unread(
            "state/.progress-series cannot be read".into(),
        )),
        None => Ok(None),
    }
}
