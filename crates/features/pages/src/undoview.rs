//! Undo last save's list (the old `ui/configundo`): only what the undo changes back, each line naming the setting as
//! Settings shows it (its section and its name, the key small), the value now and the one it goes back to in the units
//! Settings shows (on or off, min or h, "+" and "−" for a list of names). `prw_settings::undo::preview` says what
//! differs; this only words it.
use serde_json::{json, Value};

use crate::sections::{self, SECTIONS};
use crate::table::{self, Kind, Part, Setting};

/// A repo's own settings beyond the fields.
const REPO: [(&str, &str); 3] = [
    ("auto_review", "Auto review"),
    ("folder", "Local folder"),
    ("auto_rebase", "Auto-rebase check"),
];

fn find(key: &str) -> Option<(&'static Setting, &'static Part)> {
    table::SETTINGS
        .iter()
        .flat_map(|setting| setting.parts.iter().map(move |part| (setting, part)))
        .find(|(_, part)| part.key == key)
}

fn section_label(key: &str) -> &'static str {
    sections::find(key).map_or("Settings", |section| section.label)
}

/// "5 min", "1.5 min", "2 h", "1 day", "30 s": a time as Settings words it.
fn time_text(seconds: i64) -> String {
    if seconds > 0 && seconds % 86400 == 0 {
        let days = seconds / 86400;
        return format!("{days} day{}", if days == 1 { "" } else { "s" });
    }
    if seconds > 0 && seconds < 60 {
        return format!("{seconds} s");
    }
    if seconds >= 3600 && seconds % 3600 == 0 {
        return format!("{} h", seconds / 3600);
    }
    let tenths = (seconds as f64 / 6.0).round() as i64;
    if tenths % 10 == 0 {
        format!("{} min", tenths / 10)
    } else {
        format!("{}.{} min", tenths / 10, tenths % 10)
    }
}

/// One value as Settings shows it, never raw JSON.
fn shown(value: &Value, part: Option<&Part>, key: &str) -> String {
    if value.is_null() || value == &json!("") {
        return "default".into();
    }
    let text = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if let Some(Part {
        kind: Kind::Pick(choices),
        ..
    }) = part
    {
        if let Some((_, label)) = choices.iter().find(|(v, _)| *v == text) {
            return (*label).into();
        }
    }
    match value {
        Value::Bool(on) => if *on { "on" } else { "off" }.into(),
        Value::Number(number)
            if matches!(
                part,
                Some(Part {
                    kind: Kind::Time(_),
                    ..
                })
            ) =>
        {
            let seconds = number.as_i64().unwrap_or(0);
            if seconds == 0 {
                if matches!(key, "check_interval" | "after_hours_interval") {
                    "Manual"
                } else {
                    "off"
                }
                .into()
            } else {
                time_text(seconds)
            }
        }
        Value::Array(list) => format!(
            "{} entr{}",
            list.len(),
            if list.len() == 1 { "y" } else { "ies" }
        ),
        Value::Object(_) => "set".into(),
        _ if text.chars().count() > 40 => format!("{}…", text.chars().take(39).collect::<String>()),
        _ => text,
    }
}

/// "1 min → 5 min"; a list of names: "+ web, − auth".
fn what(now: &Value, back: &Value, part: Option<&Part>, key: &str) -> String {
    let names = |list: &Value| -> Option<Vec<String>> {
        list.as_array()?
            .iter()
            .map(|v| v.as_str().map(String::from))
            .collect()
    };
    match (names(now), names(back)) {
        (Some(now), Some(back)) => {
            let mut lines: Vec<String> = back
                .iter()
                .filter(|v| !now.contains(v))
                .map(|v| format!("+ {v}"))
                .collect();
            lines.extend(
                now.iter()
                    .filter(|v| !back.contains(v))
                    .map(|v| format!("− {v}")),
            );
            if lines.is_empty() {
                "the same, in another order".into()
            } else {
                lines.join(", ")
            }
        }
        _ => format!("{} → {}", shown(now, part, key), shown(back, part, key)),
    }
}

/// {section, label} of a key as Settings shows it.
fn named(key: &str) -> (&'static str, String) {
    if let Some((setting, part)) = find(key) {
        let label = if setting.parts.len() == 1 || part.label.is_empty() {
            setting.name.to_string()
        } else {
            format!("{} · {}", setting.name, part.label)
        };
        return (section_label(setting.section), label);
    }
    let own = |key: &str| {
        let rest = key.strip_prefix("repos.")?;
        let (repo, field) = rest.rsplit_once('.')?;
        let field = REPO
            .iter()
            .find(|(k, _)| *k == field)
            .map_or(field, |(_, label)| *label);
        Some(format!("{repo} · {field}"))
    };
    if key == "repos" || key.starts_with("repos.") {
        return (
            section_label("repos"),
            own(key).unwrap_or_else(|| "Repos".into()),
        );
    }
    for (prefix, label) in [("rules", "Rules"), ("groups", "Groups")] {
        if key == prefix || key.starts_with(&format!("{prefix}.")) {
            return (section_label("repos"), label.into());
        }
    }
    ("Settings", key.split('.').collect::<Vec<_>>().join(" · "))
}

/// The list as the template draws it: `{rows: [{section, label, what, key}], at, by, mark, broken, why}`.
pub fn view(preview: &Value) -> Value {
    let mut rows: Vec<(usize, Value)> = preview["changes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|change| {
            let key = change["key"].as_str().unwrap_or("");
            let (section, label) = named(key);
            let part = find(key).map(|(_, part)| part);
            let at = SECTIONS.iter().position(|s| s.label == section).unwrap_or(SECTIONS.len());
            (at, json!({"section": section, "label": label, "what": what(&change["now"], &change["back"], part, key), "key": key}))
        })
        .collect();
    rows.sort_by_key(|(at, _)| *at);
    let when = preview["at"]
        .as_str()
        .map(|at| at.replace('T', " ").trim_end_matches('Z').to_string());
    json!({"rows": rows.into_iter().map(|(_, row)| row).collect::<Vec<_>>(), "at": when.unwrap_or_default(),
        "by": preview["by"].as_str().unwrap_or(""), "mark": preview["mark"].as_str().unwrap_or(""),
        "broken": preview["broken"].as_str().unwrap_or(""), "why": preview["why"].as_str().unwrap_or("")})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_names_the_setting_and_words_its_values_in_settings_units() {
        let preview = json!({"changes": [
            {"key": "check_interval", "now": 900, "back": 300},
            {"key": "check_interval2", "now": true, "back": false},
            {"key": "repos", "now": ["web"], "back": ["api"]},
            {"key": "tickets.jira_moves.start.status", "now": "Done", "back": "—"},
        ], "at": "2026-11-05T14:32:00Z", "by": "Settings", "mark": "abc"});
        let list = view(&preview);
        let rows = list["rows"].as_array().unwrap();
        let line = |key: &str| rows.iter().find(|r| r["key"] == key).unwrap().clone();
        assert_eq!(line("check_interval")["section"], "Checking");
        assert_eq!(line("check_interval")["label"], "Check PRs every");
        assert_eq!(line("check_interval")["what"], "15 min → 5 min");
        assert_eq!(line("check_interval2")["what"], "on → off");
        assert_eq!(line("repos")["what"], "+ api, − web");
        assert_eq!(
            line("tickets.jira_moves.start.status")["label"],
            "Jira moves · Start · status"
        );
        assert_eq!(list["at"], "2026-11-05 14:32:00");
        assert_eq!(
            rows[0]["section"], "Checking",
            "Settings' order of sections"
        );
    }
}
