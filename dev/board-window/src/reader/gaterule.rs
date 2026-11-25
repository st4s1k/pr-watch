// The usage gate's rule: state/gate.json as the window reads it (the read in Rust, part 12; it was
// devboard/hooks/reader/gatemode.ts). The gate's choices, "Builds may use …" (the maintainer,
// 2026-10-15: "maybe a dropdown with usage modes ... put them together somehow beautifully", then "yes" to mockups/
// usage-onemode): gate.json's "mode", and the numbers each choice keeps, each its default where the file says none. A
// number that is no number keeps its default and says so in `bad` (red at its control); a mode it does not know says so
// too and falls back to what an older file's words say. The one place a key of gate.json meets its field is `set`/`get`.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// What builds may use of the week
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

/// The choices in the menu's order: auto first
pub const MODES: [Mode; 9] = [
    Mode::Auto,
    Mode::AutoDaily,
    Mode::Whole,
    Mode::Workdays,
    Mode::Share,
    Mode::Calendar,
    Mode::Budget,
    Mode::Rate,
    Mode::Line,
];

impl Mode {
    /// gate.json's word for it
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

    /// The modes that keep to the reset: no override, no free 12 h
    pub fn is_auto(self) -> bool {
        matches!(self, Mode::Auto | Mode::AutoDaily)
    }

    /// Whether the builds' line is a day's line from their use at the day's start: auto (daily)'s
    pub fn day_line(self) -> bool {
        matches!(self, Mode::AutoDaily)
    }

    /// Whether the builds have a line of their own: the budget's, the rate's, auto's or auto (daily)'s (not the week's line: it
    /// measures the whole week, not the builds)
    pub fn own_line(self) -> bool {
        matches!(
            self,
            Mode::Budget | Mode::Rate | Mode::Auto | Mode::AutoDaily
        )
    }
}

/// The gate's rule. `bad` has a reason for each key of gate.json it could not read, by the key ("points", "mode") or
/// "gate.json" for the file
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Gate {
    pub mode: Mode,
    pub points: f64,
    pub gap: f64,
    pub resume: bool,
    pub budget: f64,
    pub keep: f64,
    pub keep_day: f64,
    #[serde(default = "floor_default")] // an older file has none: 25
    pub floor: f64,
    pub rate: f64,
    #[serde(default)] // an older file has none: 0
    pub rate_start: f64,
    #[serde(default)] // 1: the rate's line starts from the builds' use now, not the week's start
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

/// The share of the week auto (daily) always leaves to the builds, %: the dev chat's pick (2026-11-16)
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

/// The keys gate-set writes, each with the range it keeps: (key, lowest, highest)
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
    ("corner", 0.0, 1.0),
    ("free_day", 1.0, 7.0),
    ("free_hour", 0.0, 23.0),
    ("points", f64::NEG_INFINITY, f64::INFINITY),
];

/// How a value is said in a reason: a text in quotes, the rest as it is
fn said(v: &Value) -> String {
    match v {
        Value::String(s) => format!("\"{s}\""),
        other => other.to_string(),
    }
}

impl Gate {
    /// Whether the rate's line starts from the builds' use now (the maintainer, 2026-11-12: "a line from current to the end
    /// of the week at a certain angle") and not from the week's start
    pub fn from_now(&self) -> bool {
        self.mode == Mode::Rate && self.rate_now >= 0.5
    }

    /// The rule gate.json holds (none: the file is not there). A mode is gate.json's "mode" when it is one; else an older
    /// file's words: "budget" a number is budget, "on" not false calendar, "keep" a number with "keep_on" not false share,
    /// else the whole week. Nothing rewrites the file: the first write of the board adds "mode"
    pub fn read(rule: Option<&Value>) -> Gate {
        let mut gate = Gate::default();
        let Some(rule) = rule else { return gate };
        let Some(rule) = rule.as_object() else {
            gate.bad
                .insert("gate.json".into(), "state/gate.json is not a record".into());
            return gate;
        };
        let number = |key: &str| rule.get(key).and_then(Value::as_f64);
        let old = if number("budget").is_some() {
            Mode::Budget
        } else if rule.get("on") != Some(&json!(false)) {
            Mode::Calendar
        } else if number("keep").is_some() && rule.get("keep_on") != Some(&json!(false)) {
            Mode::Share
        } else {
            Mode::Whole
        };
        gate.mode = match rule.get("mode") {
            None => old,
            Some(v) => v.as_str().and_then(Mode::of).unwrap_or_else(|| {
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

    /// Puts a value into the field gate-set's `key` names, kept in its range (a gap is not under 0); none for a key it does
    /// not know or a value of the wrong kind. A reason for the key is gone once it is set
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

    /// The value of the field gate-set's `key` names, as gate.json would hold it; none for a key it does not know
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

/// gate-set's keys, in the order the board lists them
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
