use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    Whole,
    Workdays,
    #[default]
    Calendar,
}

pub const MODES: [Mode; 3] = [Mode::Whole, Mode::Workdays, Mode::Calendar];

impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Mode::Whole => "whole",
            Mode::Workdays => "workdays",
            Mode::Calendar => "calendar",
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
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Gate {
    pub mode: Mode,
    pub points: f64,
    pub gap: f64,
    pub resume: bool,
    pub keep_day: f64,
    pub pause_start: f64,
    pub corner: f64,
    #[serde(default)]
    pub follow_line: bool,
    #[serde(default)]
    pub bad: BTreeMap<String, String>,
}

impl Default for Gate {
    fn default() -> Gate {
        Gate {
            mode: Mode::default(),
            points: 0.0,
            gap: 5.0,
            resume: true,
            keep_day: 8.0,
            pause_start: 2.0,
            corner: 1.0,
            follow_line: false,
            bad: BTreeMap::new(),
        }
    }
}

const NUMBERS: [(&str, f64, f64); 5] = [
    ("keep_day", 0.0, 100.0),
    ("pause_start", 0.0, 100.0),
    ("corner", 0.0, 10.0),
    ("points", f64::NEG_INFINITY, f64::INFINITY),
    ("gap", 0.0, f64::INFINITY),
];

fn said(v: &Value) -> String {
    match v {
        Value::String(s) => format!("\"{s}\""),
        other => other.to_string(),
    }
}

impl Gate {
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
        for key in NUMBERS.map(|n| n.0) {
            if let Some(v) = rule.get(key).filter(|v| gate.set(key, v).is_none()) {
                gate.bad.insert(
                    key.into(),
                    format!("state/gate.json: \"{key}\" is {}, not a number", said(v)),
                );
            }
        }
        gate.resume = rule.get("resume") != Some(&json!(false));
        match rule.get("follow_line") {
            None => {}
            Some(Value::Bool(on)) => gate.follow_line = *on,
            Some(v) => {
                gate.bad.insert(
                    "follow_line".into(),
                    format!(
                        "state/gate.json: \"follow_line\" is {}, not true or false",
                        said(v)
                    ),
                );
            }
        }
        gate
    }

    pub fn set(&mut self, key: &str, v: &Value) -> Option<()> {
        if key == "mode" {
            self.mode = Mode::of(v.as_str()?)?;
            self.bad.remove("mode");
            return Some(());
        }
        if key == "follow_line" {
            self.follow_line = v.as_bool()?;
            self.bad.remove(key);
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
            "pause_start" => &mut self.pause_start,
            "corner" => &mut self.corner,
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
            "pause_start" => json!(self.pause_start),
            "corner" => json!(self.corner),
            "points" => json!(self.points),
            "gap" => json!(self.gap),
            "follow_line" => json!(self.follow_line),
            _ => return None,
        })
    }
}

pub const KEYS: [&str; 7] = [
    "mode",
    "keep_day",
    "points",
    "gap",
    "pause_start",
    "corner",
    "follow_line",
];

#[cfg(test)]
#[path = "tests/gaterule.rs"]
mod tests;
