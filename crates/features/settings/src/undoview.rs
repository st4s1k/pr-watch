use num_traits::ToPrimitive;
use prw_types::whole::Whole;
use serde_json::{json, Value};

use crate::labels::Labels;
use crate::table::{self, Kind, Part, Setting};

const REPO: [(&str, &str); 3] = [
    ("auto_review", "Auto review"),
    ("folder", "Local folder"),
    ("auto_rebase", "Auto-rebase check"),
];

pub struct UndoView;

impl UndoView {
    fn find(key: &str) -> Option<(&'static Setting, &'static Part)> {
        table::SETTINGS
            .iter()
            .flat_map(|setting| setting.parts.iter().map(move |part| (setting, part)))
            .find(|(_, part)| part.key == key)
    }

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
        let tenths = Whole::of((seconds.to_f64().unwrap_or_default() / 6.0).round());
        if tenths % 10 == 0 {
            format!("{} min", tenths / 10)
        } else {
            format!("{}.{} min", tenths / 10, tenths % 10)
        }
    }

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
        if let Some(Part {
            kind: Kind::Effort, ..
        }) = part
        {
            if let Some(label) = prw_core::cli::models::Models::label_of_effort(&text) {
                return label.into();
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
                    Self::time_text(seconds)
                }
            }
            Value::Array(list) => format!(
                "{} entr{}",
                list.len(),
                if list.len() == 1 { "y" } else { "ies" }
            ),
            Value::Object(_) => "set".into(),
            _ if text.chars().count() > 40 => {
                format!("{}…", text.chars().take(39).collect::<String>())
            }
            _ => text,
        }
    }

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
            _ => format!(
                "{} → {}",
                Self::shown(now, part, key),
                Self::shown(back, part, key)
            ),
        }
    }

    fn named(key: &str) -> (&'static str, String) {
        if let Some((setting, part)) = Self::find(key) {
            let label = if setting.parts.len() == 1 || part.label.is_empty() {
                setting.name.to_string()
            } else {
                format!("{} · {}", setting.name, part.label)
            };
            return (Labels::of(setting.section), label);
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
                Labels::of("repos"),
                own(key).unwrap_or_else(|| "Repos".into()),
            );
        }
        for (prefix, label) in [
            ("rules", "Rules"),
            ("groups", "Groups"),
            ("reference_repos", "Reference repos"),
        ] {
            if key == prefix || key.starts_with(&format!("{prefix}.")) {
                return (Labels::of("repos"), label.into());
            }
        }
        ("Settings", key.split('.').collect::<Vec<_>>().join(" · "))
    }

    pub fn view_typed(preview: &Value) -> prw_answers::undo::UndoList {
        let mut rows: Vec<(usize, prw_answers::undo::UndoRow)> = preview["changes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|change| {
                let key = change["key"].as_str().unwrap_or("");
                let (section, label) = Self::named(key);
                let part = Self::find(key).map(|(_, part)| part);
                let at = Labels::position(section);
                (
                    at,
                    prw_answers::undo::UndoRow {
                        section: section.into(),
                        label,
                        what: Self::what(&change["now"], &change["back"], part, key),
                        key: key.into(),
                    },
                )
            })
            .collect();
        rows.sort_by_key(|(at, _)| *at);
        let when = preview["at"]
            .as_str()
            .map(|at| at.replace('T', " ").trim_end_matches('Z').to_string());
        prw_answers::undo::UndoList {
            rows: rows.into_iter().map(|(_, row)| row).collect(),
            at: when.unwrap_or_default(),
            by: preview["by"].as_str().unwrap_or("").into(),
            mark: preview["mark"].as_str().unwrap_or("").into(),
            broken: preview["broken"].as_str().unwrap_or("").into(),
            why: preview["why"].as_str().unwrap_or("").into(),
        }
    }

    pub fn view(preview: &Value) -> Value {
        serde_json::to_value(Self::view_typed(preview)).unwrap_or(Value::Null)
    }
}

#[cfg(test)]
#[path = "tests/undoview.rs"]
mod tests;
