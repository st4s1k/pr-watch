use prw_types::settings;
use serde_json::{json, Value};

pub struct WorkingHours {
    pub from: String,
    pub to: String,
    pub on: bool,
}

impl WorkingHours {
    pub fn saved(raw: &Value) -> Value {
        Some(settings::hours_in(raw))
            .filter(|hours| hours.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    pub fn is_on(raw: &Value) -> bool {
        settings::hours_on(settings::hours_in(raw))
    }

    pub fn of(raw: &Value) -> Self {
        let saved = settings::hours_in(raw);
        Self {
            from: settings::hours_from(saved),
            to: settings::hours_to(saved),
            on: settings::hours_on(saved),
        }
    }

    fn minutes(time: &str) -> u32 {
        settings::minutes_of(time).unwrap_or_default()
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
                Some((Self::minutes(&self.from), Self::minutes(&self.to))),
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
            let tomorrow = if minutes >= Self::minutes(&self.from) {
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
