//! Team presets: a team's repos with their switches, in one go. The built-in ones are `presets/default-presets.json`
//! (never written); yours are `<state folder>/presets.json`, with the built-in ones you hid. A file that is wrong is
//! reported and the other one still works. The changes to yours (save, delete and restore) run under one lock, each
//! written whole at once.
use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde_json::{json, Map, Value};

use crate::defaults::Defaults;
use crate::file::ConfigFile;
use crate::pattern;
use crate::preset::Preset;

pub const LOCAL: &str = "presets.json";
const LOCAL_HELP: &str = "Your own team presets, and the built-in ones you hid: written by the dashboard (Settings, Team presets). The format of presets/default-presets.json, with each preset's host in it and the evidence optional; 'hidden' lists the titles of the built-in presets not offered here.";
/// Changes from two tabs at once are both kept.
static LOCK: Mutex<()> = Mutex::new(());

/// The team presets of one state folder, with the file of the built-in ones.
pub struct Presets<'a> {
    state_dir: &'a StateDir,
    builtin: &'a Path,
}

impl<'a> Presets<'a> {
    pub fn of(state_dir: &'a StateDir, builtin: &'a Path) -> Self {
        Self { state_dir, builtin }
    }

    /// A preset of a file that passed `problems`, as the pages get it.
    fn kept(preset: &Value, host: &Value) -> Value {
        let mut found = json!({"title": Preset::text(&preset["title"]), "host": if preset["host"].as_str().is_some_and(|h| !h.is_empty()) { preset["host"].clone() } else { host.clone() },
            "jira_team": preset["jira_team"].as_str().unwrap_or(""), "repos": []});
        for entry in preset["repos"].as_array().into_iter().flatten() {
            let mut item = Map::new();
            for key in Preset::REPO_KEYS {
                item.insert(
                    key.into(),
                    entry.get(key).cloned().unwrap_or_else(|| json!("")),
                );
            }
            if entry["host"].as_str().is_some_and(|h| !h.is_empty()) {
                item.insert("host".into(), entry["host"].clone());
            }
            if let Some(list) = found["repos"].as_array_mut() {
                list.push(Value::Object(item));
            }
        }
        for key in ["hours", "check_interval"] {
            if !preset[key].is_null() {
                found[key] = preset[key].clone();
            }
        }
        for key in ["groups", "rules"] {
            if Defaults::truthy(&preset[key]) {
                found[key] = preset[key].clone();
            }
        }
        found
    }

    /// The built-in presets: `{host, org, presets, error}`. No file: none and no error.
    pub fn built_in(file: &Path) -> Value {
        let empty = json!({"host": null, "org": null, "presets": [], "error": null});
        let name = file
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let raw: Value = match fs::read_to_string(file) {
            Ok(body) => match serde_json::from_str(&body) {
                Ok(raw) => raw,
                Err(why) => {
                    return json!({"host": null, "org": null, "presets": [], "error": format!("{name}: not readable ({why})")})
                }
            },
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return empty,
            Err(why) => {
                return json!({"host": null, "org": null, "presets": [], "error": format!("{name}: not readable ({why})")})
            }
        };
        let wrong = Self::problems(&raw, false);
        if !wrong.is_empty() {
            return json!({"host": null, "org": null, "presets": [], "error": format!("{name}: {}", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; "))});
        }
        let presets: Vec<Value> = raw["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Self::kept(p, &raw["host"]))
            .collect();
        json!({"host": raw["host"], "org": raw["org"].as_str().unwrap_or(""), "presets": presets, "error": null})
    }

    /// Your presets file: `{presets, hidden, error, detail}`.
    pub fn read_local(&self) -> Value {
        let empty = json!({"presets": [], "hidden": [], "error": null});
        let file = self.state_dir.join(LOCAL);
        let raw: Value = match fs::read_to_string(&file) {
            Ok(body) => match serde_json::from_str(&body) {
                Ok(raw) => raw,
                Err(why) => {
                    return json!({"presets": [], "hidden": [], "error": format!("{LOCAL}: not readable ({why})"), "detail": why.to_string()})
                }
            },
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return empty,
            Err(why) => {
                return json!({"presets": [], "hidden": [], "error": format!("{LOCAL}: not readable ({why})"), "detail": why.to_string()})
            }
        };
        let wrong = Self::problems(&raw, true);
        if !wrong.is_empty() {
            return json!({"presets": [], "hidden": [], "error": format!("{LOCAL}: {}", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; ")), "detail": wrong.join("\n")});
        }
        let presets: Vec<Value> = raw["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Self::kept(p, &Value::Null))
            .collect();
        json!({"presets": presets, "hidden": raw["hidden"].as_array().cloned().unwrap_or_default(), "error": null})
    }

    pub(crate) fn lower(value: &Value) -> String {
        Preset::text(value).to_lowercase()
    }

    /// GET /api/presets, and what each change answers with: yours first, then the built-in ones you did not hide.
    pub fn answer(&self) -> Value {
        let (built, local) = (Self::built_in(self.builtin), self.read_local());
        let hidden: Vec<String> = local["hidden"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Self::lower)
            .collect();
        let mut presets: Vec<Value> = local["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                let mut p = p.clone();
                p["builtIn"] = json!(false);
                p
            })
            .collect();
        let mine: Vec<String> = presets.iter().map(|p| Self::lower(&p["title"])).collect();
        let built_list = built["presets"].as_array().cloned().unwrap_or_default();
        for preset in &built_list {
            let title = Self::lower(&preset["title"]);
            if !hidden.contains(&title) && !mine.contains(&title) {
                let mut one = preset.clone();
                one["builtIn"] = json!(true);
                presets.push(one);
            }
        }
        let hid: Vec<Value> = built_list
            .iter()
            .filter(|p| hidden.contains(&Self::lower(&p["title"])))
            .map(|p| p["title"].clone())
            .collect();
        json!({"host": built["host"], "org": built["org"], "presets": presets, "hidden": hid, "error": built["error"],
            "local": {"path": self.state_dir.join(LOCAL), "error": local["error"]}})
    }

    /// What is wrong with a presets file, one plain sentence each; none: it can be used.
    pub fn problems(raw: &Value, local: bool) -> Vec<String> {
        if !raw.is_object() {
            return vec!["not a JSON object".into()];
        }
        let mut found = Vec::new();
        if !local && !pattern::HOST.fits(raw["host"].as_str().unwrap_or("")) {
            found.push("host: a host name, e.g. github.com".to_string());
        }
        if local
            && !raw
                .get("hidden")
                .is_none_or(|h| h.as_array().is_some_and(|l| l.iter().all(Value::is_string)))
        {
            found.push("hidden: a list of titles".into());
        }
        let Some(presets) = raw["presets"].as_array() else {
            found.push("presets: a list".into());
            return found;
        };
        let mut titles: Vec<String> = Vec::new();
        for (index, preset) in presets.iter().enumerate() {
            if !preset.is_object() {
                found.push(format!("preset {}: not an object", index + 1));
                continue;
            }
            let title = Preset::text(&preset["title"]);
            let place = if title.is_empty() {
                format!("preset {}", index + 1)
            } else {
                title.clone()
            };
            if !title.is_empty() && titles.contains(&title.to_lowercase()) {
                found.push(format!("{place}: listed twice"));
            }
            titles.push(title.to_lowercase());
            let mut one = preset.clone();
            if local && one["host"].is_null() {
                one["host"] = json!("");
            }
            for (field, said) in Preset(&one).checks(local) {
                match field
                    .strip_prefix("repos.")
                    .and_then(|at| at.parse::<usize>().ok())
                {
                    Some(at) => found.push(format!(
                        "{place}: {}: {said}",
                        Preset::text(&preset["repos"][at]["repo"])
                    )),
                    None if ["host", "hours", "check_interval", "rules"]
                        .contains(&field.as_str()) =>
                    {
                        found.push(format!("{place}: {field}: {said}"))
                    }
                    None => found.push(format!("{place}: {said}")),
                }
            }
        }
        found
    }

    /// `change(local)` on your presets file, under its lock. What it returns is the answer; only an answer with `ok` writes
    /// the file back, whole, and its `activity` goes to the settings log. A file that could not be read is kept as
    /// presets.json.broken and a new one started.
    fn change_local(&self, change: impl FnOnce(&mut Value) -> Value) -> Value {
        let state_dir = self.state_dir;
        let _lock = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let found = self.read_local();
        let broke = !found["error"].is_null();
        let mut mine = json!({"presets": if broke { json!([]) } else { found["presets"].clone() }, "hidden": if broke { json!([]) } else { found["hidden"].clone() }});
        let mut answer = change(&mut mine);
        if answer["ok"] != json!(true) {
            return answer;
        }
        let file = state_dir.join(LOCAL);
        if broke {
            let _ = fs::rename(&file, state_dir.join(format!("{LOCAL}.broken")));
            answer["message"] = json!(format!(
                "{}. {LOCAL} could not be read: kept as {LOCAL}.broken",
                answer["message"].as_str().unwrap_or("")
            ));
        }
        let body = serde_json::to_string_pretty(
            &json!({"_help": LOCAL_HELP, "presets": mine["presets"], "hidden": mine["hidden"]}),
        )
        .unwrap_or_default();
        let temp = state_dir.join(format!("{LOCAL}.tmp"));
        if let Err(why) = fs::create_dir_all(state_dir)
            .and_then(|()| fs::write(&temp, format!("{body}\n")))
            .and_then(|()| fs::rename(&temp, &file))
        {
            return json!({"ok": false, "message": format!("{LOCAL} is not saved: {why}")});
        }
        if let Some(line) = answer
            .as_object_mut()
            .and_then(|map| map.remove("activity"))
            .and_then(|l| l.as_str().map(String::from))
        {
            Logs::new(state_dir).line(log::SETTINGS, &line);
        }
        answer
    }

    fn missing(title: &str, what: &str) -> Value {
        json!({"ok": false, "message": format!("{what}: no team preset called {}", if title.is_empty() { "(none)" } else { title })})
    }

    fn with(&self, said: Value) -> Value {
        let mut all = self.answer();
        all.as_object_mut()
            .into_iter()
            .for_each(|map| map.extend(said.as_object().cloned().unwrap_or_default()));
        all
    }

    /// The manager's form as a preset, tidied: text trimmed, an empty short name is the repo's own, an empty host is `host`.
    fn from_form(raw: &Value, host: &str) -> Value {
        let own_host = if Preset::text(&raw["host"]).is_empty() {
            host.to_string()
        } else {
            Preset::text(&raw["host"])
        };
        let mut preset = json!({"title": Preset::text(&raw["title"]), "host": own_host, "jira_team": Preset::text(&raw["jira_team"]), "repos": []});
        for entry in raw["repos"].as_array().into_iter().flatten() {
            let (repo, own) = (Preset::text(&entry["repo"]), Preset::text(&entry["host"]));
            let mut item = json!({"repo": repo, "name": if Preset::text(&entry["name"]).is_empty() { repo.rsplit('/').next().unwrap_or("").to_string() } else { Preset::text(&entry["name"]) },
                "auto_review": entry["auto_review"] != json!(false), "evidence": Preset::text(&entry["evidence"])});
            if !own.is_empty() && own.to_lowercase() != own_host.to_lowercase() {
                item["host"] = json!(own);
            }
            if let Some(list) = preset["repos"].as_array_mut() {
                list.push(item);
            }
        }
        let ends: Vec<String> = ["from", "to"]
            .iter()
            .map(|end| Preset::text(&raw["hours"][end]))
            .collect();
        if ends.iter().any(|end| !end.is_empty()) {
            let shown = |end: &String| pattern::hhmm(end).unwrap_or_else(|| end.clone());
            preset["hours"] = json!({"from": shown(&ends[0]), "to": shown(&ends[1])});
        }
        let every = Preset::text(&raw["check_interval"]);
        if !every.is_empty() {
            preset["check_interval"] = every
                .parse::<i64>()
                .map_or_else(|_| json!(every), |n| json!(n));
        }
        for key in ["groups", "rules"] {
            if Defaults::truthy(&raw[key]) {
                preset[key] = raw[key].clone();
            }
        }
        preset
    }

    /// POST /api/presets/save {"title": the preset of yours it replaces ("" for a new one), "base": that preset as the page
    /// loaded it, "preset": the manager's form}.
    pub fn save(&self, github_host: &str, request: &Value) -> Value {
        let preset = Self::from_form(&request["preset"], github_host);
        let (was, base) = (
            Preset::text(&request["title"]),
            request["base"].as_object().map(|map| {
                Value::Object(
                    map.iter()
                        .filter(|(key, _)| *key != "builtIn")
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                )
            }),
        );
        let mut errors = Map::new();
        for (field, said) in Preset(&preset).checks(true) {
            errors.entry(field).or_insert(json!(said));
        }
        let built: Vec<String> = Self::built_in(self.builtin)["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Self::lower(&p["title"]))
            .collect();
        let said = self.change_local(|local| {
            let titles: Vec<String> = local["presets"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Self::lower(&p["title"]))
                .collect();
            let at = titles.iter().position(|title| *title == was.to_lowercase());
            if !was.is_empty() && at.is_none() {
                let mut gone = Self::missing(&was, "Preset not saved");
                gone["conflict"] = json!("gone");
                return gone;
            }
            if let (Some(at), Some(base)) = (at.filter(|_| !was.is_empty()), &base) {
                if local["presets"][at] != *base {
                    return json!({"ok": false, "conflict": "changed", "message": format!("{was} changed in another tab since you opened it")});
                }
            }
            let title = Self::lower(&preset["title"]);
            if built.contains(&title) && title != was.to_lowercase() {
                errors
                    .entry("title")
                    .or_insert(json!("a built-in preset has this title"));
            } else if title != was.to_lowercase() && titles.contains(&title) {
                errors
                    .entry("title")
                    .or_insert(json!("another preset of yours has this title"));
            }
            if !errors.is_empty() {
                return json!({"ok": false, "errors": errors, "message": "Some fields need a fix."});
            }
            match at.filter(|_| !was.is_empty()) {
                Some(at) => local["presets"][at] = preset.clone(),
                None => local["presets"]
                    .as_array_mut()
                    .into_iter()
                    .for_each(|list| list.push(preset.clone())),
            }
            json!({"ok": true, "errors": {}, "message": format!("Saved {}", Preset::text(&preset["title"])), "activity": format!("team preset saved: {}", Preset::text(&preset["title"]))})
        });
        self.with(said)
    }

    /// POST /api/presets/delete {"title"}: a preset of yours is deleted; a built-in one is only hidden here.
    pub fn delete(&self, request: &Value) -> Value {
        let title = Preset::text(&request["title"]);
        let built: Vec<String> = Self::built_in(self.builtin)["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Preset::text(&p["title"]))
            .collect();
        let said = self.change_local(|local| {
            let at = local["presets"]
                .as_array()
                .into_iter()
                .flatten()
                .position(|p| Self::lower(&p["title"]) == title.to_lowercase());
            if let Some(at) = at {
                let gone = local["presets"]
                    .as_array_mut()
                    .map(|list| list.remove(at))
                    .unwrap_or_default();
                return json!({"ok": true, "message": format!("Deleted {}", Preset::text(&gone["title"])), "activity": format!("team preset deleted: {}", Preset::text(&gone["title"]))});
            }
            let Some(name) = built
                .iter()
                .find(|found| found.to_lowercase() == title.to_lowercase())
            else {
                return Self::missing(&title, "Preset not deleted");
            };
            let mut said =
                json!({"ok": true, "message": format!("Hid {name}: Restore built-ins brings it back")});
            if !local["hidden"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|h| Self::lower(h) == name.to_lowercase())
            {
                local["hidden"]
                    .as_array_mut()
                    .into_iter()
                    .for_each(|list| list.push(json!(name)));
                said["activity"] = json!(format!("team preset hidden: {name}"));
            }
            said
        });
        self.with(said)
    }

    /// POST /api/presets/restore: the built-in presets you hid are offered again.
    pub fn restore(&self) -> Value {
        let built: Vec<String> = Self::built_in(self.builtin)["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Preset::text(&p["title"]))
            .collect();
        let said = self.change_local(|local| {
            let hidden: Vec<String> = local["hidden"]
                .as_array()
                .into_iter()
                .flatten()
                .map(Self::lower)
                .collect();
            let back: Vec<&String> = built
                .iter()
                .filter(|title| hidden.contains(&title.to_lowercase()))
                .collect();
            local["hidden"] = json!([]);
            if back.is_empty() {
                return json!({"ok": true, "message": "No built-in preset was hidden"});
            }
            let names = back
                .iter()
                .map(|b| b.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            json!({"ok": true, "message": format!("Back: {names}"), "activity": format!("team presets shown again: {names}")})
        });
        self.with(said)
    }

    /// POST /api/presets/preview {"title", "config"}: that preset merged into the page's config, with the changes.
    pub fn preview(&self, request: &Value) -> Value {
        let title = Preset::text(&request["title"]);
        let found = self.answer();
        let preset = found["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| Preset::text(&p["title"]).to_lowercase() == title.to_lowercase());
        let Some(preset) = preset else {
            let message = found["error"].as_str().map_or_else(
                || {
                    format!(
                        "no team preset called {}",
                        if title.is_empty() { "(none)" } else { &title }
                    )
                },
                String::from,
            );
            return json!({"ok": false, "message": message});
        };
        let config = if request["config"].is_object() {
            request["config"].clone()
        } else {
            ConfigFile::of(self.state_dir)
                .read_raw()
                .ok()
                .flatten()
                .unwrap_or_else(|| json!({}))
        };
        let (merged, changes) = Preset(preset).apply(&config);
        json!({"ok": true, "title": preset["title"], "config": merged, "changes": changes})
    }
}
