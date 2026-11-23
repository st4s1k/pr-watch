//! The settings the window draws (`GET /api/settings/fields`): for each section of the table its settings, each part with
//! the value Settings shows, its default and the choices of a list. A switch, text, number, interval, clock or pick is
//! saved one key at a time (`Apply::set`), as is a Jira status, a pick of the statuses read from Jira. A tool of the page
//! (repos, rules, groups, a list of lines, the presets, skills, the phone, the statuses read) is a part of its own kind
//! (`repos`, `rules`, `groups`, `lines`, `tool`) the window draws by its key, and reads and presses through its own address.
//! Left out are the sections that have a screen of their own (GitHub, Jira, Usage), the look (Theme, Reduce animations)
//! and, while Jira is signed out, the settings that need it. The window works out nothing.
use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::defaults::Defaults;
use crate::file::ConfigFile;
use crate::intervals::Intervals;
use crate::table::{Kind, Lines, Part, Setting, SETTINGS};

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
    /// value, default, live, choices}]}`, with no Jira status read.
    pub fn answer(&self) -> Value {
        self.answer_with(Jira::signed_in(self.state_dir), &[])
    }

    /// The same with Jira signed in or not (`jira`) and `statuses`, the names read from the project, which a Jira status
    /// part lists after "— (no move)".
    pub fn answer_with(&self, jira: bool, statuses: &[String]) -> Value {
        self.answer_found(jira, statuses, "")
    }

    /// The same keeping only the settings Search keeps for `find` (all of them with none): a section with none left is
    /// not in the answer.
    pub fn answer_found(&self, jira: bool, statuses: &[String], find: &str) -> Value {
        let raw = ConfigFile::of(self.state_dir).read_or_empty();
        let defaults = Defaults::page();
        let find = find.trim();
        let mut sections: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        for setting in SETTINGS
            .iter()
            .filter(|s| Self::shown(s, jira) && (find.is_empty() || s.matches(find)))
        {
            let one = Self::setting(setting, &raw, &defaults, statuses);
            sections.entry(setting.section).or_default().push(one);
        }
        json!({"sections": sections})
    }

    fn shown(setting: &Setting, jira: bool) -> bool {
        !OWN_SCREEN.contains(&setting.section)
            && (jira || !setting.jira)
            && setting.parts.iter().all(|part| part.kind.in_window())
    }

    fn setting(setting: &Setting, raw: &Value, defaults: &Value, statuses: &[String]) -> Value {
        let parts: Vec<Value> = setting
            .parts
            .iter()
            .map(|part| Self::part(part, raw, defaults, statuses))
            .collect();
        json!({
            "name": setting.name, "help": setting.help, "advanced": setting.advanced, "group": setting.group,
            "parts": parts,
        })
    }

    fn part(part: &Part, raw: &Value, defaults: &Value, statuses: &[String]) -> Value {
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
            Kind::Status(none) => ("pick", Self::statuses(none, &value, statuses)),
            Kind::Repos => ("repos", vec![]),
            Kind::Rules => ("rules", vec![]),
            Kind::Lines(Lines::Groups) => ("groups", vec![]),
            Kind::Lines(Lines::Plain) => ("lines", vec![]),
            Kind::Tool(_) => ("tool", vec![]),
            Kind::Look | Kind::Action(_) => ("", vec![]),
        };
        json!({
            "key": part.key, "label": part.label, "kind": kind, "value": value, "default": text_of(default),
            "live": live, "choices": choices,
        })
    }

    /// A Jira status list: "— (no move)" when the part has one, then the names read from the project, and the one in force
    /// when the project has no such status ("X · gone") or none was read yet (then it is the only choice).
    fn statuses(none: &str, value: &str, names: &[String]) -> Vec<Value> {
        let mut all: Vec<Value> = Some(none)
            .filter(|none| !none.is_empty())
            .map(|none| json!(["—", none]))
            .into_iter()
            .collect();
        all.extend(names.iter().map(|name| json!([name, name])));
        if value != "—" && !names.iter().any(|name| name == value) {
            let words = if names.is_empty() {
                value.to_string()
            } else {
                format!("{value} · gone")
            };
            all.push(json!([value, words]));
        }
        all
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
            Kind::Time(_) | Kind::Status(_) if Defaults::empty(saved) => Some(text_of(default))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| {
                    if matches!(part.kind, Kind::Status(_)) {
                        "—"
                    } else {
                        "0"
                    }
                    .into()
                }),
            Kind::Pick(choices) if Defaults::empty(saved) => Some(text_of(default))
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| choices.first().map_or(String::new(), |c| c.0.to_string())),
            Kind::Lines(Lines::Plain) => saved
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n"),
            Kind::Repos | Kind::Rules | Kind::Lines(Lines::Groups) | Kind::Tool(_) => String::new(),
            Kind::Text
            | Kind::Number
            | Kind::Time(_)
            | Kind::Status(_)
            | Kind::Look
            | Kind::Clock
            | Kind::Pick(_)
            | Kind::Action(_) => text_of(saved),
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
