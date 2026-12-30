use std::collections::HashSet;

use serde_json::Value;

pub const DEFAULT_INTERVAL: u64 = 300;
pub const LEAST_INTERVAL: u64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlackKeys {
    pub on: bool,
    pub channels: Vec<String>,
    pub interval: u64,
    pub client_id: String,
}

impl Default for SlackKeys {
    fn default() -> Self {
        Self {
            on: false,
            channels: Vec::new(),
            interval: DEFAULT_INTERVAL,
            client_id: String::new(),
        }
    }
}

impl SlackKeys {
    pub fn from_config(config: &Value) -> Self {
        let Some(block) = config["slack"].as_object() else {
            return Self::default();
        };
        let on = block.get("on").and_then(Value::as_bool).unwrap_or(false);
        let channels = Self::clean_channels(block.get("channels"));
        let interval = block
            .get("interval")
            .and_then(Value::as_u64)
            .map_or(DEFAULT_INTERVAL, |secs| secs.max(LEAST_INTERVAL));
        let client_id = block
            .get("client_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default()
            .to_string();
        Self {
            on,
            channels,
            interval,
            client_id,
        }
    }

    fn clean_channels(raw: Option<&Value>) -> Vec<String> {
        let Some(items) = raw.and_then(Value::as_array) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for item in items {
            let Some(text) = item.as_str() else {
                continue;
            };
            let trimmed = text.trim();
            let clean = trimmed.strip_prefix('#').unwrap_or(trimmed).trim();
            if clean.is_empty() {
                continue;
            }
            if seen.insert(clean.to_string()) {
                out.push(clean.to_string());
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "tests/slackkeys.rs"]
mod tests;
