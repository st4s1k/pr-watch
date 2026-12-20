use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::keymaperror::KeyMapError;

const MODIFIERS: [&str; 4] = ["Cmd", "Ctrl", "Alt", "Shift"];

const MOST: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap(BTreeMap<String, String>);

impl KeyMap {
    pub fn parse_map(entries: &BTreeMap<String, String>) -> Result<KeyMap, KeyMapError> {
        if entries.len() > MOST {
            return Err(KeyMapError::TooMany(MOST));
        }
        let mut kept = BTreeMap::new();
        for (name, key) in entries {
            if !Self::is_name(name) {
                return Err(KeyMapError::NotAName(name.clone()));
            }
            Self::check(name, key)?;
            kept.insert(name.clone(), key.clone());
        }
        Self::once(&kept)?;
        Ok(KeyMap(kept))
    }

    pub fn parse(value: &Value) -> Result<KeyMap, KeyMapError> {
        let Some(object) = value.as_object() else {
            return Err(KeyMapError::NotAnObject);
        };
        if object.len() > MOST {
            return Err(KeyMapError::TooMany(MOST));
        }
        let mut entries = BTreeMap::new();
        for (name, key) in object {
            if !Self::is_name(name) {
                return Err(KeyMapError::NotAName(name.clone()));
            }
            let Some(key) = key.as_str() else {
                return Err(KeyMapError::NotText(name.clone()));
            };
            entries.insert(name.clone(), key.to_string());
        }
        Self::parse_map(&entries)
    }

    pub fn to_value(&self) -> Value {
        Value::Object(
            self.0
                .iter()
                .map(|(name, key)| (name.clone(), Value::String(key.clone())))
                .collect::<Map<_, _>>(),
        )
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.0
    }

    fn is_name(name: &str) -> bool {
        (1..=32).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }

    fn check(name: &str, key: &str) -> Result<(), KeyMapError> {
        if key.is_empty() {
            return Ok(());
        }
        let mut parts: Vec<&str> = key.split('+').collect();
        let last = parts.pop().unwrap_or_default();
        let is_key = (1..=32).contains(&last.len())
            && last.bytes().all(|b| b.is_ascii_alphanumeric())
            && !MODIFIERS.contains(&last);
        let mut rank = 0;
        for part in &parts {
            match MODIFIERS.iter().position(|m| m == part) {
                Some(at) if at >= rank => rank = at + 1,
                _ => return Err(KeyMapError::NotAKey(name.to_string())),
            }
        }
        if !is_key {
            return Err(KeyMapError::NotAKey(name.to_string()));
        }
        if !parts.iter().any(|m| ["Cmd", "Ctrl", "Alt"].contains(m)) {
            return Err(KeyMapError::NeedsModifier(name.to_string()));
        }
        Ok(())
    }

    fn once(kept: &BTreeMap<String, String>) -> Result<(), KeyMapError> {
        let mut held: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (name, key) in kept.iter().filter(|(_, key)| !key.is_empty()) {
            held.entry(key).or_default().push(name);
        }
        match held.iter().find(|(_, names)| names.len() > 1) {
            Some((key, names)) => {
                let (last, first) = names.split_last().unwrap_or((&"", &[]));
                Err(KeyMapError::OnTwo {
                    key: key.to_string(),
                    first: first.join(", "),
                    last: last.to_string(),
                })
            }
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "tests/keymap.rs"]
mod tests;
