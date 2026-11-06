//! Claude Code's own model and effort, the ones a session runs with when PR Watch passes no `--model` or `--effort`,
//! for Settings' "Default" choices of Model per kind of session ("Default · Opus 5.5", "Default · High"). Read only,
//! never written, no network: each as Claude Code picks it, its env variable first (settings.json's `env`, then this
//! process's), then settings.json. The model: `ANTHROPIC_MODEL`, else `model`, else the shipped table's first. The
//! effort of a model: `CLAUDE_CODE_EFFORT_LEVEL`, else that model's own `modelSettings.<its id>.effortLevel`, else
//! `effortLevel`. When nothing tells, the word is "Claude Code's" (the old `bin/reviews/claudedefaults.py`).
use serde_json::Value;

/// (the value a row keeps, its name, its id): the models a row can name, in Claude Code's /model order.
const TABLE: &[(&str, &str, &str)] = &[
    ("opus", "Opus 5.5", "claude-opus-5-5"),
    ("fable", "Fable 5.1", "claude-fable-5-1"),
    ("sonnet", "Sonnet 5.5", "claude-sonnet-5-5"),
    ("haiku", "Haiku 5.5", "claude-haiku-5-5"),
];
const EFFORTS: &[(&str, &str)] = &[
    ("low", "Low"),
    ("medium", "Medium"),
    ("high", "High"),
    ("xhigh", "Extra high"),
    ("max", "Max"),
];
const UNKNOWN: &str = "Claude Code's";

pub struct Claude {
    settings: Value,
    own: String,
    /// `CLAUDE_CODE_EFFORT_LEVEL` of the process.
    env_effort: String,
}

fn bare(model: &str) -> &str {
    let model = model.trim();
    model.rsplit_once('[').map_or(model, |(plain, _)| plain)
}

/// (family, major, minor) of an id like `claude-opus-5-5`, `claude-haiku-4-5-20251001` or Bedrock's
/// `us.anthropic.claude-opus-5-5-v1:0`.
fn parts(model: &str) -> Option<(String, String, Option<String>)> {
    let text = bare(model);
    let rest = &text[text.find("claude-")? + 7..];
    let mut each = rest.split('-');
    let family = each
        .next()
        .filter(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_lowercase()))?;
    let major = each
        .next()
        .filter(|m| m.chars().all(|c| c.is_ascii_digit()) && !m.is_empty())?;
    let minor = each
        .next()
        .filter(|m| m.len() <= 2 && !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()));
    Some((family.into(), major.into(), minor.map(String::from)))
}

fn family(model: &str) -> String {
    parts(model).map_or_else(|| bare(model).to_lowercase(), |(family, ..)| family)
}

fn plain(model: &str) -> String {
    parts(model).map_or_else(String::new, |(family, major, minor)| {
        format!(
            "claude-{family}-{major}{}",
            minor.map_or(String::new(), |m| format!("-{m}"))
        )
    })
}

fn name(model: &str) -> String {
    match parts(model) {
        Some((family, major, minor)) => {
            let mut first = family.chars();
            let head: String = first
                .next()
                .map(|c| c.to_ascii_uppercase())
                .into_iter()
                .chain(first)
                .collect();
            format!(
                "{head} {major}{}",
                minor.map_or(String::new(), |m| format!(".{m}"))
            )
        }
        None => TABLE
            .iter()
            .find(|(value, ..)| *value == family(model))
            .map_or_else(|| bare(model).to_string(), |(_, name, _)| name.to_string()),
    }
}

/// An id for a family: the table's.
fn id_of(family: &str) -> Option<&'static str> {
    TABLE
        .iter()
        .find(|(value, ..)| *value == family)
        .map(|(.., id)| *id)
}

impl Claude {
    pub fn read() -> Claude {
        let settings = prw_core::claude::settings_path()
            .and_then(|path| prw_core::claude::read_settings(&path).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        Claude::of(settings, |name| std::env::var(name).ok())
    }

    /// Claude Code's settings, and the process's environment (`env`).
    pub fn of(settings: Value, env: impl Fn(&str) -> Option<String>) -> Claude {
        let env_effort = env("CLAUDE_CODE_EFFORT_LEVEL")
            .unwrap_or_default()
            .trim()
            .to_string();
        let mut claude = Claude {
            settings,
            own: String::new(),
            env_effort,
        };
        let picked = claude.chosen("ANTHROPIC_MODEL", "model", None, &env);
        claude.own = match picked.as_str() {
            "" => TABLE[0].2.to_string(),
            text if parts(text).is_some() => text.to_string(),
            text => id_of(&family(text)).map_or(text.to_string(), String::from),
        };
        claude
    }

    /// The env variable (settings.json's `env`, then the process's), else the model's own `key`, else the settings'.
    fn chosen(
        &self,
        variable: &str,
        key: &str,
        entry: Option<&Value>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> String {
        let text = |value: Option<&Value>| {
            value
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(String::from)
        };
        text(self.settings["env"].get(variable))
            .or_else(|| {
                env(variable)
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty())
            })
            .or_else(|| text(entry.and_then(|entry| entry.get(key))))
            .or_else(|| text(self.settings.get(key)))
            .unwrap_or_default()
    }

    /// The id a row's model runs as: Claude Code's own for Default, else the family's (Claude Code's own when it is of
    /// that family).
    fn id(&self, model: &str) -> String {
        if model.is_empty() || model == "default" {
            return self.own.clone();
        }
        if family(&self.own) == model {
            return self.own.clone();
        }
        id_of(model).map_or_else(|| model.to_string(), String::from)
    }

    /// The effort word a row's model runs at, or "" when nothing tells.
    pub fn effort(&self, model: &str) -> String {
        let id = self.id(model);
        let each = &self.settings["modelSettings"];
        let entry = [id.as_str(), plain(&id).as_str()]
            .iter()
            .find_map(|key| each.get(*key).filter(|e| e.is_object()));
        let level = self.settings["env"]["CLAUDE_CODE_EFFORT_LEVEL"]
            .as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(String::from)
            .or(Some(self.env_effort.clone()).filter(|t| !t.is_empty()))
            .or_else(|| {
                entry
                    .and_then(|e| e["effortLevel"].as_str())
                    .map(String::from)
            })
            .or_else(|| self.settings["effortLevel"].as_str().map(String::from))
            .unwrap_or_default();
        EFFORTS
            .iter()
            .find(|(value, _)| *value == level.trim())
            .map_or(String::new(), |(_, word)| word.to_string())
    }

    /// The models of a row's list: Default naming what Claude Code runs, then the named ones.
    pub fn models(&self) -> Vec<(String, String)> {
        let mut all = vec![(
            "default".to_string(),
            format!("Default · {}", name(&self.own)),
        )];
        all.extend(TABLE.iter().map(|(value, ..)| {
            (value.to_string(), {
                let mut chars = value.chars();
                chars
                    .next()
                    .map(|c| c.to_ascii_uppercase())
                    .into_iter()
                    .chain(chars)
                    .collect()
            })
        }));
        all
    }

    /// The efforts of a row's list: Default naming the effort of the row's model.
    pub fn efforts(&self, model: &str) -> Vec<(String, String)> {
        let said = self.effort(model);
        let mut all = vec![(
            "default".to_string(),
            format!(
                "Default · {}",
                if said.is_empty() { UNKNOWN } else { &said }
            ),
        )];
        all.extend(
            EFFORTS
                .iter()
                .map(|(value, word)| (value.to_string(), word.to_string())),
        );
        all
    }

    /// The Default effort's words for each model of the list, as the page's script keeps them in step with a pick.
    pub fn follows(&self) -> Value {
        let mut each = serde_json::Map::new();
        for (value, _) in self.models() {
            let said = self.effort(&value);
            each.insert(
                value,
                Value::String(if said.is_empty() {
                    UNKNOWN.into()
                } else {
                    said
                }),
            );
        }
        Value::Object(each)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn nothing_chosen_is_the_tables_first_and_the_settings_effort() {
        let claude = Claude::of(json!({"effortLevel": "high"}), none);
        assert_eq!(claude.models()[0].1, "Default · Opus 5.5");
        assert_eq!(claude.efforts("default")[0].1, "Default · High");
    }

    #[test]
    fn the_model_and_the_effort_follow_claude_codes_order() {
        let settings = json!({"model": "sonnet[1m]", "effortLevel": "high", "env": {"ANTHROPIC_MODEL": "claude-haiku-4-5-20251001"},
            "modelSettings": {"claude-haiku-4-5": {"effortLevel": "low"}, "claude-opus-5-5": {"effortLevel": "max"}}});
        let claude = Claude::of(settings, none);
        assert_eq!(
            claude.models()[0].1,
            "Default · Haiku 4.5",
            "settings.json's env beats `model`"
        );
        assert_eq!(
            claude.effort("default"),
            "Low",
            "the model's own effort beats effortLevel"
        );
        assert_eq!(claude.effort("opus"), "Max");
        assert_eq!(claude.effort("sonnet"), "High");
        let env = |name: &str| (name == "CLAUDE_CODE_EFFORT_LEVEL").then(|| "xhigh".to_string());
        assert_eq!(
            Claude::of(json!({"effortLevel": "low"}), env).effort("opus"),
            "Extra high",
            "the env variable beats all"
        );
    }

    #[test]
    fn when_nothing_tells_the_effort_says_claude_codes() {
        let claude = Claude::of(json!({}), none);
        assert_eq!(claude.efforts("opus")[0].1, "Default · Claude Code's");
        assert_eq!(claude.follows()["haiku"], "Claude Code's");
    }

    #[test]
    fn an_alias_is_named_by_the_table_and_an_id_by_its_own_parts() {
        let claude = Claude::of(json!({"model": "opus"}), none);
        assert_eq!(claude.models()[0].1, "Default · Opus 5.5");
        let claude = Claude::of(json!({}), |n| {
            (n == "ANTHROPIC_MODEL").then(|| "us.anthropic.claude-sonnet-5-5-v1:0".to_string())
        });
        assert_eq!(claude.models()[0].1, "Default · Sonnet 5.5");
    }
}
