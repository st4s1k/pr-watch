use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct WeekSeries {
    pub points: Vec<[f64; 2]>,
    pub opens: f64,
    pub days: Vec<String>,
    pub start: String,
    pub builds: Vec<[f64; 2]>,
    pub prwatch: Vec<[f64; 2]>,
    #[serde(default)]
    pub extra: Vec<[f64; 2]>,
    #[serde(default)]
    pub extra_cap: Option<f64>,
    #[serde(default)]
    pub falls: Vec<Fall>,
}

fn path(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
                .collect()
        })
        .unwrap_or_default()
}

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

pub fn read(kept: &mut Kept, tools: &Path) -> Result<Option<WeekSeries>, Error> {
    let file = DevHome::of(tools).join("state/.progress-series");
    match kept.read(&file) {
        Some(text) => parse(&text).map(Some),
        None if file.exists() => Err(Error::Unread(
            "state/.progress-series cannot be read".into(),
        )),
        None => Ok(None),
    }
}
