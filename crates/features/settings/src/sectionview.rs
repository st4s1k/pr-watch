//! The settings the window draws as plain fields (`GET /api/settings/fields`): for each section of the table the settings
//! whose parts are switches, texts, numbers, intervals, clocks or picks, each with the value Settings shows, its default and
//! the choices of a list. A setting that is a tool of the page (repos, rules, Jira statuses, skills, the phone) is left out,
//! as are the sections that have a screen of their own (GitHub, Jira, Usage), and the settings that need Jira while it is
//! signed out. The window saves each key one by one (`Apply::set`); it works out nothing.
use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::defaults::Defaults;
use crate::file::ConfigFile;
use crate::intervals::Intervals;
use crate::table::{Kind, Part, Setting, SETTINGS};

/// The sections with a screen of their own in the window.
const OWN_SCREEN: [&str; 3] = ["github", "jira", "usage"];

/// The plain settings of one state folder.
pub struct SectionView<'a> {
    state_dir: &'a StateDir,
}

fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    key.split('.').fold(value, |value, name| &value[name])
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl<'a> SectionView<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// `{sections: {<key>: [setting, ...]}}`, a setting as `{name, help, advanced, group, parts: [{key, label, kind,
    /// value, default, live, choices}]}`.
    pub fn answer(&self) -> Value {
        let raw = ConfigFile::of(self.state_dir).read_or_empty();
        let defaults = Defaults::page();
        let jira = Jira::signed_in(self.state_dir);
        let mut sections: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for setting in SETTINGS.iter().filter(|s| Self::shown(s, jira)) {
            let one = Self::setting(setting, &raw, &defaults);
            sections.entry(setting.section).or_default().push(one);
        }
        json!({"sections": sections})
    }

    fn shown(setting: &Setting, jira: bool) -> bool {
        !OWN_SCREEN.contains(&setting.section)
            && (jira || !setting.jira)
            && setting.parts.iter().all(|part| part.kind.is_plain())
    }

    fn setting(setting: &Setting, raw: &Value, defaults: &Value) -> Value {
        let parts: Vec<Value> = setting
            .parts
            .iter()
            .map(|part| Self::part(part, raw, defaults))
            .collect();
        json!({
            "name": setting.name, "help": setting.help, "advanced": setting.advanced, "group": setting.group,
            "parts": parts,
        })
    }

    fn part(part: &Part, raw: &Value, defaults: &Value) -> Value {
        let saved = at(raw, part.key);
        let default = at(defaults, part.key);
        let value = Self::value(part, saved, default);
        let live = part.gate.is_empty() || Self::value_of(part.gate, raw, defaults) == "true";
        let (kind, choices) = match part.kind {
            Kind::Switch => ("switch", vec![]),
            Kind::Text => ("text", vec![]),
            Kind::Number => ("number", vec![]),
            Kind::Clock => ("clock", vec![]),
            Kind::Pick(choices) => ("pick", Self::pairs(choices)),
            Kind::Time(name) => ("time", Self::times(name, &value)),
            Kind::Status(_)
            | Kind::Look
            | Kind::Lines(_)
            | Kind::Repos
            | Kind::Action(_)
            | Kind::Rules
            | Kind::Tool(_) => ("", vec![]),
        };
        json!({
            "key": part.key, "label": part.label, "kind": kind, "value": value, "default": text_of(default),
            "live": live, "choices": choices,
        })
    }

    /// What a field shows: a switch and a list their effective value, a text or number what is saved (its default is the
    /// hint under it).
    fn value(part: &Part, saved: &Value, default: &Value) -> String {
        match part.kind {
            Kind::Switch => {
                let on = if Defaults::empty(saved) {
                    Defaults::truthy(default)
                } else {
                    Defaults::truthy(saved)
                };
                on.to_string()
            }
            Kind::Time(_) if Defaults::empty(saved) => Some(text_of(default))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| "0".into()),
            Kind::Pick(choices) if Defaults::empty(saved) => Some(text_of(default))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| choices.first().map_or(String::new(), |c| c.0.to_string())),
            Kind::Text
            | Kind::Number
            | Kind::Time(_)
            | Kind::Status(_)
            | Kind::Look
            | Kind::Clock
            | Kind::Pick(_)
            | Kind::Lines(_)
            | Kind::Repos
            | Kind::Action(_)
            | Kind::Rules
            | Kind::Tool(_) => text_of(saved),
        }
    }

    /// The value of a key of the table that gates another (always a switch).
    fn value_of(key: &str, raw: &Value, defaults: &Value) -> String {
        SETTINGS
            .iter()
            .flat_map(|setting| setting.parts)
            .find(|part| part.key == key)
            .map(|part| Self::value(part, at(raw, key), at(defaults, key)))
            .unwrap_or_default()
    }

    fn pairs(choices: &[(&str, &str)]) -> Vec<Value> {
        choices.iter().map(|(v, l)| json!([v, l])).collect()
    }

    /// An interval's presets and, when the value is none of them, the value as a number and its unit.
    fn times(kind: &str, value: &str) -> Vec<Value> {
        let mut all: Vec<Value> = Intervals::presets(kind)
            .iter()
            .map(|(at, name, _)| json!([at.to_string(), name]))
            .collect();
        if let Ok(seconds) = value.parse::<i64>() {
            if !Intervals::presets(kind)
                .iter()
                .any(|(at, ..)| *at == seconds)
            {
                all.push(json!([value, Self::say(seconds)]));
            }
        }
        all
    }

    /// Seconds as a custom value reads: "2 h", "90 min", else "100 s".
    fn say(seconds: i64) -> String {
        match (seconds % 3600 == 0, seconds % 60 == 0) {
            (true, _) => format!("{} h", seconds / 3600),
            (_, true) => format!("{} min", seconds / 60),
            _ => format!("{seconds} s"),
        }
    }
}

#[cfg(test)]
#[path = "tests/sectionview.rs"]
mod tests;
