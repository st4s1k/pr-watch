use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::time::UNIX_EPOCH;

use prw_answers::settings::ConfigSaveOutcome;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::apply::{Apply, UNDO_BY};
use crate::changes::Changes;
use crate::check::validate;
use crate::file::ConfigFile;

pub struct Undo<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Undo<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn files(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        let file = self.state_dir.config();
        (
            fs::read(&file).ok(),
            fs::read(file.with_extension("json.bak")).ok(),
        )
    }

    fn mark(now: Option<&[u8]>, back: Option<&[u8]>) -> String {
        let mut hasher = DefaultHasher::new();
        (ConfigFile::stamp_of(now), back).hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }

    fn saved_by(&self, at: i64) -> Value {
        let text = fs::read_to_string(self.state_dir.log(log::SETTINGS)).unwrap_or_default();
        for line in text.lines().rev() {
            let Some((stamp, said)) = line.split_once(' ') else {
                continue;
            };
            let by = said
                .strip_prefix("config changed: ")
                .and_then(|rest| rest.rsplit_once(" ("))
                .map(|(_, by)| by.trim_end_matches(')'));
            if let (Some(then), Some(by)) = (clock::parse(stamp), by) {
                if (then - at).abs() <= 5 {
                    return json!(match by.split_once(": ") {
                        Some(("dashboard", what)) => what.to_string(),
                        Some(("phone", what)) => format!("{what} on the phone"),
                        _ => by.to_string(),
                    });
                }
            }
        }
        Value::Null
    }

    fn moved(now: &Value, back: &Value) -> (Vec<String>, Vec<String>) {
        let names = |config: &Value| -> Vec<(String, String)> {
            config["repos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|repo| {
                    let full = repo["repo"].as_str()?.to_string();
                    let name = repo["name"].as_str().filter(|n| !n.is_empty()).map_or_else(
                        || full.rsplit('/').next().unwrap_or("").to_string(),
                        String::from,
                    );
                    Some((full, name))
                })
                .collect()
        };
        let (one, two) = (names(now), names(back));
        let only = |from: &[(String, String)], other: &[(String, String)]| -> Vec<String> {
            from.iter()
                .filter(|(full, _)| !other.iter().any(|(f, _)| f == full))
                .map(|(_, name)| name.clone())
                .collect()
        };
        (only(&one, &two), only(&two, &one))
    }

    pub fn preview(&self, git: Option<&dyn Git>) -> Value {
        let (now_text, back_text) = self.files();
        let backup = self.state_dir.config().with_extension("json.bak");
        let previous = back_text
            .as_ref()
            .and_then(|text| serde_json::from_slice::<Value>(text).ok());
        let Some(previous) = previous.filter(Value::is_object) else {
            return json!({"changes": [], "why": "No earlier save to go back to."});
        };
        let at = fs::metadata(&backup)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
        let said = json!({"at": clock::stamp(at), "by": self.saved_by(at), "mark": Self::mark(now_text.as_deref(), back_text.as_deref())});
        let with = |more: Value| {
            let mut all = said.clone();
            all.as_object_mut()
                .into_iter()
                .for_each(|map| map.extend(more.as_object().cloned().unwrap_or_default()));
            all
        };
        let (errors, back) = validate(&previous, git, None);
        if let Some((field, problem)) = errors.iter().next() {
            return with(
                json!({"changes": [], "why": format!("The version before the last save no longer saves: {field}: {}.", problem.as_str().unwrap_or(""))}),
            );
        }
        let now = match now_text
            .as_ref()
            .map(|text| serde_json::from_slice::<Value>(text))
        {
            Some(Ok(now)) if now.is_object() => now,
            Some(_) => {
                return with(
                    json!({"changes": [], "broken": ConfigFile::of(self.state_dir).read_raw().err().map_or_else(|| "config.json does not read".into(), |why| why.to_string())}),
                )
            }
            None => json!({}),
        };
        let mut listed: Vec<Value> = Changes::between(&now, &back)
            .rows()
            .into_iter()
            .filter(|row| {
                !row["key"].as_str().is_some_and(|key| {
                    key.starts_with("repos.")
                        && (key.ends_with(" added") || key.ends_with(" removed"))
                        || key == "phone_access"
                })
            })
            .collect();
        let (gone, come) = Self::moved(&now, &back);
        if !gone.is_empty() || !come.is_empty() {
            listed.push(json!({"key": "repos", "now": gone, "back": come}));
        }
        let why = listed
            .is_empty()
            .then_some("The last save changed nothing that is still different.");
        with(json!({"changes": listed, "why": why}))
    }

    fn fail_outcome(message: &str) -> ConfigSaveOutcome {
        ConfigSaveOutcome {
            ok: false,
            message: Some(message.into()),
            ..ConfigSaveOutcome::default()
        }
    }

    pub fn rollback_typed(
        &self,
        mark: Option<&str>,
        git: Option<&dyn Git>,
        account: Result<&dyn GitHost, &str>,
    ) -> ConfigSaveOutcome {
        let (now_text, back_text) = self.files();
        let Some(back) = back_text.as_ref() else {
            return Self::fail_outcome("no previous version to restore");
        };
        if mark.is_some_and(|given| given != Self::mark(now_text.as_deref(), back_text.as_deref()))
        {
            return Self::fail_outcome(
                "Settings changed since Undo opened: nothing restored. Open it again.",
            );
        }
        let Ok(previous) = serde_json::from_slice::<Value>(back) else {
            return Self::fail_outcome("the previous config no longer validates");
        };
        let mut result =
            Apply::of(self.state_dir).apply_typed(&previous, false, Some(UNDO_BY), git, account);
        let said = if result.ok {
            "previous config restored"
        } else {
            "the previous config no longer validates"
        };
        result.message = Some(said.into());
        result
    }

    pub fn rollback(
        &self,
        request: &Value,
        git: Option<&dyn Git>,
        account: Result<&dyn GitHost, &str>,
    ) -> Value {
        serde_json::to_value(self.rollback_typed(request["mark"].as_str(), git, account))
            .unwrap_or(Value::Null)
    }
}
