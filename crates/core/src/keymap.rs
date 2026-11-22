//! The window's changed keys: the actions whose key is not the default, each by its name (`check-now`) with its key as
//! text (`Cmd+K`), or `""` for no key. One owner of what a kept key may look like, for `prw serve` and the memory.
use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::keymaperror::KeyMapError;

/// The modifiers a key's text may start with, in the order it writes them. Cmd is the system's command key (Cmd on
/// macOS, Ctrl elsewhere), so the text means the same on every system.
const MODIFIERS: [&str; 4] = ["Cmd", "Ctrl", "Alt", "Shift"];

/// The most actions one map may name.
const MOST: usize = 64;

/// The changed keys as kept: action name to key text. Only what differs from the default is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap(BTreeMap<String, String>);

impl KeyMap {
    /// The map in `value`, or the rule it breaks, in words for the one who typed it. An object of at most 64 actions: a
    /// name of 1 to 32 of `a-z`, `0-9` and `-`; a key that is `""` or its modifiers in the order Cmd, Ctrl, Alt, Shift
    /// and a key of 1 to 32 letters or digits (the window records any key `egui` names, the longest 17 letters), with
    /// Cmd, Ctrl or Alt among the modifiers, so typing in a field never runs an action; and no key on two actions.
    pub fn parse(value: &Value) -> Result<KeyMap, KeyMapError> {
        let Some(object) = value.as_object() else {
            return Err(KeyMapError::NotAnObject);
        };
        if object.len() > MOST {
            return Err(KeyMapError::TooMany(MOST));
        }
        let mut kept = BTreeMap::new();
        for (name, key) in object {
            if !Self::is_name(name) {
                return Err(KeyMapError::NotAName(name.clone()));
            }
            let Some(key) = key.as_str() else {
                return Err(KeyMapError::NotText(name.clone()));
            };
            Self::check(name, key)?;
            kept.insert(name.clone(), key.to_string());
        }
        Self::once(&kept)?;
        Ok(KeyMap(kept))
    }

    /// The map as the JSON it came in.
    pub fn to_value(&self) -> Value {
        Value::Object(
            self.0
                .iter()
                .map(|(name, key)| (name.clone(), Value::String(key.clone())))
                .collect::<Map<_, _>>(),
        )
    }

    /// Each action with its key text, by action name.
    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.0
    }

    fn is_name(name: &str) -> bool {
        (1..=32).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }

    /// One key's text: no key, or modifiers in order and a key, with a modifier that is not Shift alone.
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

    /// No key on two actions; `""` is no key, so it may repeat.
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
