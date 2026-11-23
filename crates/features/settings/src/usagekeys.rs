//! The keys of config.json's `usage` block the window saves one by one (`Apply::set`): the read and resume switches, the
//! budget and the stops of the week and of the 5-hour window, and the resume gap. Each key says which value it takes.
use prw_core::usagelimits::UsageChoices;
use serde_json::{json, Value};

use crate::fields::whole;

/// What a key of the usage block takes.
enum Takes {
    Switch,
    Pick(&'static [i64], &'static str),
    Gap,
}

/// One key of the usage block: its name under `usage` and what it takes.
pub struct UsageKey {
    pub name: &'static str,
    takes: Takes,
}

const KEYS: [UsageKey; 7] = [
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
];

impl UsageKey {
    /// The key `usage.<name>` names, None for any other.
    pub fn of(key: &str) -> Option<&'static UsageKey> {
        let name = key.strip_prefix("usage.")?;
        KEYS.iter().find(|one| one.name == name)
    }

    /// What `given` saves as: `Null` for an empty value (the key goes, so it is its default), else the number or the
    /// switch; or the rule it breaks.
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
            Takes::Pick(_, _) if text.is_empty() => Ok(Value::Null),
            Takes::Pick(list, rule) => whole(&json!(text))
                .filter(|n| list.contains(n))
                .map(|n| json!(n))
                .ok_or(rule),
            Takes::Gap if text.is_empty() => Ok(Value::Null),
            Takes::Gap => {
                const RULE: &str =
                    "a number above 0, up to 100, in % of your week, or empty for the default";
                let gap: f64 = text.parse().map_err(|_| RULE)?;
                if !(gap > 0.0 && gap <= 100.0) {
                    return Err(RULE);
                }
                Ok(if gap.fract() == 0.0 {
                    json!(gap as i64)
                } else {
                    json!(gap)
                })
            }
        }
    }
}
