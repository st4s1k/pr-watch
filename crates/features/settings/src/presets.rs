//! Team presets: a team's repos with their switches, in one go. Only presets a person added exist: they live in
//! `<state folder>/presets.json`. A file that is wrong is reported and left as it is. The changes (save and delete)
//! run under one lock, each written whole at once.
use prw_core::log::{self, Logs};
use prw_core::statedir::StateDir;
use std::fs;
use std::sync::Mutex;

use serde_json::{json, Map, Value};

use crate::defaults::Defaults;
use crate::file::ConfigFile;
use crate::pattern;
use crate::preset::Preset;
use crate::presetform::{self, editing_of, Editing};

pub const LOCAL: &str = "presets.json";
const LOCAL_HELP: &str = "Your own team presets: written by the dashboard (Settings, Team presets). Each preset has its title, host, Jira team and repos; the evidence of a repo is optional.";
/// Changes from two tabs at once are both kept.
static LOCK: Mutex<()> = Mutex::new(());

/// The team presets of one state folder.
pub struct Presets<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Presets<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    /// A preset of a file that passed `problems`, as the pages get it.
    fn kept(preset: &Value) -> Value {
        let mut found = json!({"title": Preset::text(&preset["title"]), "host": if preset["host"].as_str().is_some_and(|h| !h.is_empty()) { preset["host"].clone() } else { Value::Null },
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

    /// Your presets file: `{presets, error, detail}`.
    pub fn read_local(&self) -> Value {
        let broken = |detail: String| json!({"presets": [], "error": format!("{LOCAL}: not readable ({detail})"), "detail": detail});
        let raw: Value = match fs::read_to_string(self.state_dir.join(LOCAL)) {
            Ok(body) => match serde_json::from_str(&body) {
                Ok(raw) => raw,
                Err(why) => return broken(why.to_string()),
            },
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                return json!({"presets": [], "error": null})
            }
            Err(why) => return broken(why.to_string()),
        };
        let wrong = Self::problems(&raw);
        if !wrong.is_empty() {
            return json!({"presets": [], "error": format!("{LOCAL}: {}", wrong.iter().take(3).cloned().collect::<Vec<_>>().join("; ")), "detail": wrong.join("\n")});
        }
        let presets: Vec<Value> = raw["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Self::kept)
            .collect();
        json!({"presets": presets, "error": null})
    }

    pub(crate) fn lower(value: &Value) -> String {
        Preset::text(value).to_lowercase()
    }

    /// GET /api/presets, and what each change answers with: `{presets, error, path}`.
    pub fn answer(&self) -> Value {
        let local = self.read_local();
        json!({"presets": local["presets"], "error": local["error"], "path": self.state_dir.join(LOCAL)})
    }

    /// What is wrong with a presets file, one plain sentence each; none: it can be used.
    pub fn problems(raw: &Value) -> Vec<String> {
        if !raw.is_object() {
            return vec!["not a JSON object".into()];
        }
        let mut found = Vec::new();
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
            if one["host"].is_null() {
                one["host"] = json!("");
            }
            for (field, said) in Preset(&one).checks() {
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
        let mut mine = json!({"presets": if broke { json!([]) } else { found["presets"].clone() }});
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
        let body =
            serde_json::to_string_pretty(&json!({"_help": LOCAL_HELP, "presets": mine["presets"]}))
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
        let (was, base) = (Preset::text(&request["title"]), request["base"].as_object());
        let mut errors = Map::new();
        for (field, said) in Preset(&preset).checks() {
            errors.entry(field).or_insert(json!(said));
        }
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
            if let (Some(at), Some(base)) = (at.filter(|_| !was.is_empty()), base) {
                if local["presets"][at].as_object() != Some(base) {
                    return json!({"ok": false, "conflict": "changed", "message": format!("{was} changed in another tab since you opened it")});
                }
            }
            let title = Self::lower(&preset["title"]);
            if title != was.to_lowercase() && titles.contains(&title) {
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

    /// POST /api/presets/delete {"title"}: that preset of yours is deleted.
    pub fn delete(&self, request: &Value) -> Value {
        let title = Preset::text(&request["title"]);
        let said = self.change_local(|local| {
            let at = local["presets"]
                .as_array()
                .into_iter()
                .flatten()
                .position(|p| Self::lower(&p["title"]) == title.to_lowercase());
            let Some(at) = at else {
                return Self::missing(&title, "Preset not deleted");
            };
            let gone = local["presets"]
                .as_array_mut()
                .map(|list| list.remove(at))
                .unwrap_or_default();
            json!({"ok": true, "message": format!("Deleted {}", Preset::text(&gone["title"])), "activity": format!("team preset deleted: {}", Preset::text(&gone["title"]))})
        });
        self.with(said)
    }

    /// One of yours by its title, in any case.
    pub fn find(&self, title: &str) -> Option<Value> {
        self.answer()["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|preset| Preset::text(&preset["title"]).eq_ignore_ascii_case(title))
            .cloned()
    }

    /// Your config as a preset with no title: the repos you watch with their switches, your hours, check interval and Jira
    /// team, and your groups and rules.
    pub fn of_config(&self) -> Value {
        let raw = ConfigFile::of(self.state_dir).read_or_empty();
        let host = prw_core::config::Settings::of(self.state_dir).github_host();
        let hours = &raw["working_hours"];
        let repos: Vec<Value> = raw["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|repo| {
                let own = repo["host"].as_str().unwrap_or("");
                json!({"repo": repo["repo"], "name": repo["name"], "auto_review": repo["auto_review"] != json!(false),
                    "host": if own.eq_ignore_ascii_case(&host) { "" } else { own }})
            })
            .collect();
        let mut preset = json!({"title": "", "host": host, "jira_team": raw["jira_team"],
            "check_interval": raw["check_interval"], "repos": repos, "groups": raw["groups"], "rules": raw["rules"]});
        if hours["on"] == json!(true) {
            preset["hours"] = json!({"from": hours["from"], "to": hours["to"]});
        }
        preset
    }

    /// The editor a press opens: `edit` one of yours, `copy` one of yours as a new one, `blank` or `config` (your config as a
    /// preset). None when `title` is not one of yours.
    pub fn open(&self, how: &str, title: &str) -> Option<Editing> {
        let host = prw_core::config::Settings::of(self.state_dir).github_host();
        match how {
            "edit" => self.find(title).map(|preset| {
                editing_of(
                    &preset,
                    format!("Edit {title}"),
                    presetform::text(&preset, "title"),
                )
            }),
            "copy" => self.find(title).map(|preset| {
                let mut copy = preset.clone();
                copy["title"] = json!(format!("{title} copy"));
                editing_of(&copy, format!("New preset: a copy of {title}"), "")
            }),
            "blank" => Some(editing_of(&json!({"host": host}), "New preset".into(), "")),
            "config" => Some(editing_of(
                &self.of_config(),
                "New preset from your config".into(),
                "",
            )),
            _ => None,
        }
    }

    /// A sentence for what a preset changed: "Core: 1 repo added, Check PRs every 1 minute → 2 minutes."
    pub fn said(title: &str, changes: &Value) -> String {
        let count = |key: &str| changes[key].as_array().map_or(0, Vec::len);
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let mut parts = vec![format!("{} added", plural(count("added"), "repo"))];
        if count("changed") > 0 {
            parts.push(format!("{} changed", plural(count("changed"), "repo")));
        }
        for one in changes["settings"].as_array().into_iter().flatten() {
            parts.push(format!(
                "{} {} → {}",
                one["what"].as_str().unwrap_or(""),
                one["from"].as_str().unwrap_or(""),
                one["to"].as_str().unwrap_or("")
            ));
        }
        format!(
            "{title}: {}. Undo last save puts it back.",
            parts.join(", ")
        )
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
