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
pub const SPEND_LANES: [&str; 4] = ["tools", "app", "bugs", "tests"];
pub const SPEND_UNTILS: [&str; 5] = ["tools", "app", "bugs", "tests", "time"];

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
    pub spend: f64,
    #[serde(default)]
    pub spend_until: String,
    #[serde(default)]
    pub spend_at: Option<i64>,
    #[serde(default)]
    pub spend_end: Option<i64>,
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
            spend: 0.0,
            spend_until: String::new(),
            spend_at: None,
            spend_end: None,
            bad: BTreeMap::new(),
        }
    }
}

const NUMBERS: [(&str, f64, f64); 6] = [
    ("keep_day", 0.0, 100.0),
    ("pause_start", 0.0, 100.0),
    ("corner", 0.0, 10.0),
    ("points", f64::NEG_INFINITY, f64::INFINITY),
    ("gap", 0.0, f64::INFINITY),
    ("spend", 0.0, 50.0),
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
        if let Some(v) = rule
            .get("spend_until")
            .filter(|v| gate.set("spend_until", v).is_none())
        {
            gate.bad.insert(
                "spend_until".into(),
                format!(
                    "state/gate.json: \"spend_until\" is {}, not one of {}",
                    said(v),
                    SPEND_UNTILS.join(", ")
                ),
            );
        }
        for key in ["spend_at", "spend_end"] {
            if let Some(v) = rule.get(key).filter(|v| gate.set(key, v).is_none()) {
                gate.bad.insert(
                    key.into(),
                    format!("state/gate.json: \"{key}\" is {}, not a timestamp", said(v)),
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
        if key == "spend_until" {
            match v {
                Value::Null => self.spend_until.clear(),
                Value::String(s) if s.is_empty() || SPEND_UNTILS.contains(&s.as_str()) => {
                    self.spend_until.clone_from(s);
                }
                _ => return None,
            }
            self.bad.remove(key);
            return Some(());
        }
        if key == "spend_at" || key == "spend_end" {
            let at = match v {
                Value::Null => None,
                _ => Some(v.as_i64()?),
            };
            if key == "spend_at" {
                self.spend_at = at;
            } else {
                self.spend_end = at;
            }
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
            "spend" => &mut self.spend,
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
            "spend" => json!(self.spend),
            "spend_until" => json!(self.spend_until),
            "spend_at" => json!(self.spend_at),
            "spend_end" => json!(self.spend_end),
            _ => return None,
        })
    }
}

pub const KEYS: [&str; 11] = [
    "mode",
    "keep_day",
    "points",
    "gap",
    "pause_start",
    "corner",
    "follow_line",
    "spend",
    "spend_until",
    "spend_at",
    "spend_end",
];

#[cfg(test)]
#[path = "tests/gaterule.rs"]
mod tests;
