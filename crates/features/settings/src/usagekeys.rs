use prw_types::usagelimits::UsageChoices;
use prw_types::whole::Whole;
use serde_json::{json, Value};

use crate::fields::whole;

enum Takes {
    Switch,
    Pick(&'static [i64], &'static str),
    Gap,
    Mode,
    Range {
        lo: f64,
        hi: f64,
        rule: &'static str,
    },
    Timestamp,
}

pub struct UsageKey {
    pub name: &'static str,
    takes: Takes,
}

const KEYS: [UsageKey; 16] = [
    UsageKey {
        name: "read",
        takes: Takes::Switch,
    },
    UsageKey {
        name: "week",
        takes: Takes::Pick(
            &UsageChoices::SHARES,
            "5, 10, 20, 30 or 50 %, or empty for no limit",
        ),
    },
    UsageKey {
        name: "window",
        takes: Takes::Pick(
            &UsageChoices::SHARES,
            "5, 10, 20, 30 or 50 %, or empty for no limit",
        ),
    },
    UsageKey {
        name: "stop_week",
        takes: Takes::Pick(&UsageChoices::STOPS, "70, 80 or 90 %, or empty for off"),
    },
    UsageKey {
        name: "stop_window",
        takes: Takes::Pick(&UsageChoices::STOPS, "70, 80 or 90 %, or empty for off"),
    },
    UsageKey {
        name: "resume",
        takes: Takes::Switch,
    },
    UsageKey {
        name: "gap",
        takes: Takes::Gap,
    },
    UsageKey {
        name: "mode",
        takes: Takes::Mode,
    },
    UsageKey {
        name: "follow_line",
        takes: Takes::Switch,
    },
    UsageKey {
        name: "points",
        takes: Takes::Range {
            lo: -100.0,
            hi: 50.0,
            rule: "a number from -100 to 50, in % of your week",
        },
    },
    UsageKey {
        name: "keep_day",
        takes: Takes::Range {
            lo: 0.0,
            hi: 100.0,
            rule: "a number from 0 to 100, in % of your week",
        },
    },
    UsageKey {
        name: "pause_start",
        takes: Takes::Range {
            lo: 0.0,
            hi: 100.0,
            rule: "a number from 0 to 100",
        },
    },
    UsageKey {
        name: "corner",
        takes: Takes::Range {
            lo: 0.0,
            hi: 10.0,
            rule: "a number from 0 to 10",
        },
    },
    UsageKey {
        name: "spend",
        takes: Takes::Range {
            lo: 0.0,
            hi: 50.0,
            rule: "a number from 0 to 50, in % of your week",
        },
    },
    UsageKey {
        name: "spend_at",
        takes: Takes::Timestamp,
    },
    UsageKey {
        name: "spend_end",
        takes: Takes::Timestamp,
    },
];

fn clean_number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e12 {
        json!(Whole::of(value))
    } else {
        json!(value)
    }
}

impl UsageKey {
    pub fn of(key: &str) -> Option<&'static UsageKey> {
        let name = key.strip_prefix("usage.")?;
        KEYS.iter().find(|one| one.name == name)
    }

    pub fn value(&self, given: &Value) -> Result<Value, &'static str> {
        let text = match given {
            Value::String(text) => text.trim().to_string(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        match &self.takes {
            Takes::Switch => match text.as_str() {
                "true" | "on" => Ok(json!(true)),
                "false" | "off" => Ok(json!(false)),
                _ => Err("on or off"),
            },
            Takes::Pick(_, _)
            | Takes::Gap
            | Takes::Mode
            | Takes::Range { .. }
            | Takes::Timestamp
                if text.is_empty() =>
            {
                Ok(Value::Null)
            }
            Takes::Pick(list, rule) => whole(&json!(text))
                .filter(|n| list.contains(n))
                .map(|n| json!(n))
                .ok_or(rule),
            Takes::Gap => {
                const RULE: &str =
                    "a number from 0 to 100, in % of your week, or empty for the default";
                let gap: f64 = text.parse().map_err(|_| RULE)?;
                if !gap.is_finite() || !(0.0..=100.0).contains(&gap) {
                    return Err(RULE);
                }
                Ok(clean_number(gap))
            }
            Takes::Mode => match text.to_ascii_lowercase().as_str() {
                "whole" | "workdays" | "calendar" => Ok(json!(text.to_ascii_lowercase())),
                _ => Err("whole, workdays or calendar"),
            },
            Takes::Range { lo, hi, rule } => {
                let value: f64 = text.parse().map_err(|_| *rule)?;
                if !value.is_finite() || value < *lo || value > *hi {
                    return Err(rule);
                }
                Ok(clean_number(value))
            }
            Takes::Timestamp => {
                const RULE: &str = "a positive epoch timestamp in seconds, or empty";
                let ts: i64 = text.parse().map_err(|_| RULE)?;
                if ts < 0 {
                    return Err(RULE);
                }
                Ok(json!(ts))
            }
        }
    }
}
