use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Auto,
    AutoDaily,
    Whole,
    Workdays,
    Share,
    #[default]
    Calendar,
    Budget,
    Rate,
    Line,
}

pub const MODES: [Mode; 3] = [Mode::Whole, Mode::Workdays, Mode::Calendar];

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::AutoDaily => "auto-daily",
            Mode::Whole => "whole",
            Mode::Workdays => "workdays",
            Mode::Share => "share",
            Mode::Calendar => "calendar",
            Mode::Budget => "budget",
            Mode::Rate => "rate",
            Mode::Line => "line",
        }
    }

    pub fn of(key: &str) -> Option<Mode> {
        MODES.into_iter().find(|m| m.key() == key)
    }

    pub fn read(word: &str) -> Option<Mode> {
        match word {
            "share" => Some(Mode::Workdays),
            "line" | "budget" | "rate" | "auto" | "auto-daily" => Some(Mode::Calendar),
            _ => Mode::of(word),
        }
    }

    pub fn is_auto(self) -> bool {
        matches!(self, Mode::Auto | Mode::AutoDaily)
    }

    pub fn day_line(self) -> bool {
        matches!(self, Mode::AutoDaily)
    }

    pub fn own_line(self) -> bool {
        matches!(
            self,
            Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily
        )
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Gate {
    pub mode: Mode,
    pub points: f64,
    pub gap: f64,
    pub resume: bool,
    pub budget: f64,
    pub keep: f64,
    pub keep_day: f64,
    #[serde(default = "floor_default")]
    pub floor: f64,
    pub rate: f64,
    #[serde(default)]
    pub rate_start: f64,
    #[serde(default)]
    pub rate_now: f64,
    pub start: f64,
    pub under: f64,
    pub pause_start: f64,
    pub corner: f64,
    pub free_day: f64,
    pub free_hour: f64,
    #[serde(default)]
    pub bad: BTreeMap<String, String>,
}

fn floor_default() -> f64 {
    25.0
}

impl Default for Gate {
    fn default() -> Gate {
        Gate {
            mode: Mode::default(),
            points: 0.0,
            gap: 5.0,
            resume: true,
            budget: 40.0,
            keep: 20.0,
            keep_day: 8.0,
            floor: floor_default(),
            rate: 5.0,
            rate_start: 0.0,
            rate_now: 0.0,
            start: 5.0,
            under: 5.0,
            pause_start: 2.0,
            corner: 1.0,
            free_day: 5.0,
            free_hour: 17.0,
            bad: BTreeMap::new(),
        }
    }
}

const NUMBERS: [(&str, f64, f64); 14] = [
    ("floor", 0.0, 100.0),
    ("keep_day", 0.0, 100.0),
    ("keep", 0.0, 100.0),
    ("budget", 0.0, 100.0),
    ("rate", 0.0, 100.0),
    ("rate_start", 0.0, 100.0),
    ("rate_now", 0.0, 1.0),
    ("start", 0.0, 100.0),
    ("under", 0.0, 100.0),
    ("pause_start", 0.0, 100.0),
    ("corner", 0.0, 10.0),
    ("free_day", 1.0, 7.0),
    ("free_hour", 0.0, 23.0),
    ("points", f64::NEG_INFINITY, f64::INFINITY),
];

fn said(v: &Value) -> String {
    match v {
        Value::String(s) => format!("\"{s}\""),
        other => other.to_string(),
    }
}

impl Gate {
    pub fn from_now(&self) -> bool {
        self.mode == Mode::Rate && self.rate_now >= 0.5
    }

    pub fn read(rule: Option<&Value>) -> Gate {
        let mut gate = Gate::default();
        let Some(rule) = rule else { return gate };
        let Some(rule) = rule.as_object() else {
            gate.bad
                .insert("gate.json".into(), "state/gate.json is not a record".into());
            return gate;
        };
        let number = |key: &str| rule.get(key).and_then(Value::as_f64);
        let old = if number("budget").is_some() || rule.get("on") != Some(&json!(false)) {
            Mode::Calendar
        } else if number("keep").is_some() && rule.get("keep_on") != Some(&json!(false)) {
            Mode::Workdays
        } else {
            Mode::Whole
        };
        gate.mode = match rule.get("mode") {
            None => old,
            Some(v) => v.as_str().and_then(Mode::read).unwrap_or_else(|| {
                gate.bad.insert(
                    "mode".into(),
                    format!(
                        "state/gate.json: \"mode\" is {}, not one of the gate's choices",
                        said(v)
                    ),
                );
                old
            }),
        };
        for key in NUMBERS.map(|n| n.0).into_iter().chain(["gap"]) {
            if let Some(v) = rule.get(key).filter(|v| gate.set(key, v).is_none()) {
                gate.bad.insert(
                    key.into(),
                    format!("state/gate.json: \"{key}\" is {}, not a number", said(v)),
                );
            }
        }
        gate.resume = rule.get("resume") != Some(&json!(false));
        gate
    }

    pub fn set(&mut self, key: &str, v: &Value) -> Option<()> {
        if key == "mode" {
            self.mode = Mode::of(v.as_str()?)?;
            self.bad.remove("mode");
            return Some(());
        }
        let n = v.as_f64().filter(|n| !n.is_nan())?;
        let (low, top) = NUMBERS
            .iter()
            .find(|(k, _, _)| *k == key)
            .map_or((0.0, f64::INFINITY), |(_, low, top)| (*low, *top));
        let n = n.clamp(low, top);
        let field = match key {
            "keep_day" => &mut self.keep_day,
            "floor" => &mut self.floor,
            "keep" => &mut self.keep,
            "budget" => &mut self.budget,
            "rate" => &mut self.rate,
            "rate_start" => &mut self.rate_start,
            "rate_now" => &mut self.rate_now,
            "start" => &mut self.start,
            "under" => &mut self.under,
            "pause_start" => &mut self.pause_start,
            "corner" => &mut self.corner,
            "free_day" => &mut self.free_day,
            "free_hour" => &mut self.free_hour,
            "points" => &mut self.points,
            "gap" => &mut self.gap,
            _ => return None,
        };
        *field = n;
        self.bad.remove(key);
        Some(())
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        Some(match key {
            "mode" => json!(self.mode.key()),
            "keep_day" => json!(self.keep_day),
            "floor" => json!(self.floor),
            "keep" => json!(self.keep),
            "budget" => json!(self.budget),
            "rate" => json!(self.rate),
            "rate_start" => json!(self.rate_start),
            "rate_now" => json!(self.rate_now),
            "start" => json!(self.start),
            "under" => json!(self.under),
            "pause_start" => json!(self.pause_start),
            "corner" => json!(self.corner),
            "free_day" => json!(self.free_day),
            "free_hour" => json!(self.free_hour),
            "points" => json!(self.points),
            "gap" => json!(self.gap),
            _ => return None,
        })
    }
}

pub const KEYS: [&str; 16] = [
    "mode",
    "keep_day",
    "floor",
    "keep",
    "points",
    "gap",
    "pause_start",
    "corner",
    "budget",
    "rate_now",
    "rate_start",
    "rate",
    "start",
    "under",
    "free_day",
    "free_hour",
];

#[cfg(test)]
#[path = "tests/gaterule.rs"]
mod tests;
