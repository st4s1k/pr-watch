use prw_types::settings;
use serde_json::{json, Value};

use crate::pattern;

const FROM: &str = "08:00";
const TO: &str = "19:00";

pub struct WorkingHours {
    pub from: String,
    pub to: String,
    pub on: bool,
}

fn minutes_of(time: &str) -> u32 {
    time.split_once(':').map_or(0, |(hour, minute)| {
        hour.parse::<u32>().unwrap_or(0) * 60 + minute.parse::<u32>().unwrap_or(0)
    })
}

impl WorkingHours {
    pub fn saved(raw: &Value) -> Value {
        [&raw["working_hours"], &raw["auto_review"]["hours"]]
            .into_iter()
            .find(|hours| hours.as_object().is_some_and(|map| !map.is_empty()))
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    pub fn is_on(raw: &Value) -> bool {
        let hours = Self::saved(raw);
        hours["on"].as_bool().unwrap_or_else(|| {
            ["from", "to"].iter().any(|end| {
                hours[end]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty())
            })
        })
    }

    pub fn of(raw: &Value) -> Self {
        let saved = Self::saved(raw);
        let end = |key: &str, default: &str| {
            saved[key]
                .as_str()
                .and_then(pattern::hhmm)
                .unwrap_or_else(|| default.into())
        };
        Self {
            from: end("from", FROM),
            to: end("to", TO),
            on: Self::is_on(raw),
        }
    }

    pub fn window(&self) -> String {
        if self.from == self.to {
            "all day".into()
        } else {
            format!("{}–{}", self.from, self.to)
        }
    }

    pub fn now(&self, minutes: u32) -> (String, bool) {
        if !self.on {
            return ("always".into(), true);
        }
        (
            self.window(),
            settings::within(
                Some((minutes_of(&self.from), minutes_of(&self.to))),
                minutes,
            ),
        )
    }

    pub fn text(&self, active: bool, minutes: u32) -> String {
        if !self.on {
            "always".into()
        } else if self.from == self.to {
            "all day".into()
        } else if active {
            "active now".into()
        } else {
            let tomorrow = if minutes >= minutes_of(&self.from) {
                "tomorrow "
            } else {
                ""
            };
            format!("waits until {tomorrow}{}", self.from)
        }
    }
}

#[cfg(test)]
#[path = "tests/workinghours.rs"]
mod tests;
