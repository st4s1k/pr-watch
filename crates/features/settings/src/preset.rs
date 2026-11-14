//! A team preset: what is wrong with it, and merged into a config, with what that changes: the preview the page shows
//! before it saves the merged config its normal way. Nothing is written here.
use serde_json::{json, Map, Value};

use crate::defaults::Defaults;
use crate::fields::{broken, field};
use crate::pattern;
use crate::rows::Rows;
use crate::workinghours::WorkingHours;

/// One team preset, as a value of a presets file or of the manager's form.
pub struct Preset<'a>(pub &'a Value);

impl Preset<'_> {
    /// The keys of a repo of a preset.
    pub(crate) const REPO_KEYS: [&'static str; 4] = ["repo", "name", "auto_review", "evidence"];

    /// A value as trimmed text: null is "".
    pub fn text(value: &Value) -> String {
        match value {
            Value::Null => String::new(),
            Value::String(text) => text.trim().to_string(),
            other => other.to_string(),
        }
    }

    /// What is wrong with one preset, as (field, text) pairs. A preset of yours (`local`) needs no evidence.
    pub fn checks(&self, local: bool) -> Vec<(String, String)> {
        let preset = self.0;
        let mut found = Vec::new();
        let mut add = |field: &str, said: &str| found.push((field.to_string(), said.to_string()));
        if Self::text(&preset["title"]).is_empty() {
            add("title", "no title");
        }
        if preset.get("host").is_some()
            && !pattern::HOST.fits(preset["host"].as_str().unwrap_or(""))
        {
            add("host", "a host name, e.g. github.com");
        }
        if !preset["jira_team"].is_null() && !preset["jira_team"].is_string() {
            add("jira_team", "jira_team is not text");
        }
        let repos = preset["repos"].as_array().filter(|repos| !repos.is_empty());
        if repos.is_none() {
            add("repos", "no repos");
        }
        let needed: &[&str] = if local {
            &Self::REPO_KEYS[..3]
        } else {
            &Self::REPO_KEYS
        };
        let (mut seen, mut names): (Vec<(String, String)>, Vec<String>) = (Vec::new(), Vec::new());
        for (index, entry) in repos.into_iter().flatten().enumerate() {
            let field = format!("repos.{index}");
            if !entry.is_object() || needed.iter().any(|key| entry.get(*key).is_none()) {
                add("repos", &format!("each repo needs {}", needed.join(", ")));
                continue;
            }
            let (repo, name, host) = (
                Preset::text(&entry["repo"]),
                Preset::text(&entry["name"]),
                Preset::text(&entry["host"]),
            );
            let place = (
                if host.is_empty() {
                    Preset::text(&preset["host"])
                } else {
                    host.clone()
                }
                .to_lowercase(),
                repo.to_lowercase(),
            );
            if !pattern::REPO.fits(&repo) {
                add(&field, "not owner/name");
            } else if seen.contains(&place) {
                add(&field, "listed twice");
            }
            if !pattern::NAME.fits(&name) || names.contains(&name) {
                add(&field, "short name must be unique, letters/digits/dashes");
            }
            if !host.is_empty() && !pattern::HOST.fits(&host) {
                add(&field, "host must be a host name");
            }
            if !entry["auto_review"].is_boolean() {
                add(&field, "auto_review is true or false");
            }
            if !local && Preset::text(&entry["evidence"]).is_empty() {
                add(&field, "no evidence");
            }
            seen.push(place);
            names.push(name);
        }
        if let Some(hours) = preset.get("hours").filter(|h| !h.is_null()) {
            let fits = ["from", "to"]
                .iter()
                .all(|end| hours[end].as_str().and_then(pattern::hhmm).is_some());
            if !fits {
                add(
                    "hours",
                    "from and to, a time of day, 24 h (HH:MM, e.g. 08:00)",
                );
            }
        }
        if let (Some(every), Some(rule)) = (
            preset.get("check_interval").filter(|e| !e.is_null()),
            field("check_interval"),
        ) {
            if !every.is_i64() || broken(rule, every).is_some() {
                add("check_interval", rule.rule);
            }
        }
        if !preset["groups"].is_null() || !preset["rules"].is_null() {
            let groups = if preset["groups"].is_null() {
                json!({})
            } else {
                preset["groups"].clone()
            };
            let rules = if preset["rules"].is_null() {
                json!([])
            } else {
                preset["rules"].clone()
            };
            let (_, _, problem) = Rows::review_rules(&json!({"groups": groups, "rules": rules}));
            if problem.is_some() || !rules.is_array() {
                add(
                    "rules",
                    &problem.map_or_else(|| "rules: a list".into(), |(_, said)| said),
                );
            }
        }
        found
    }

    fn window_text(hours: &Value) -> String {
        if hours["on"] == json!(false) {
            "off (always)".into()
        } else if hours["from"] == hours["to"] {
            "all day".into()
        } else {
            format!(
                "{}–{}",
                Preset::text(&hours["from"]),
                Preset::text(&hours["to"])
            )
        }
    }

    fn interval_text(seconds: &Value) -> String {
        match seconds.as_i64() {
            Some(0) => "manual".into(),
            Some(n) if n % 3600 == 0 => format!("{} h", n / 3600),
            Some(n) if n % 60 == 0 => format!("{} min", n / 60),
            Some(n) => format!("{n} s"),
            None => seconds.to_string(),
        }
    }

    fn level_name(level: &str) -> &'static str {
        match level {
            "full" => "Full review",
            "comments" => "Comments only",
            "ask" => "Only when you ask",
            _ => "Not reviewed",
        }
    }

    /// What a rule sets, for the preview: "Full review, manual approve".
    fn rule_text(rule: &Value) -> String {
        let mut parts: Vec<String> = rule["review_level"]
            .as_str()
            .filter(|l| ["full", "comments", "ask", "none"].contains(l))
            .map(|l| vec![Self::level_name(l).to_string()])
            .unwrap_or_default();
        for (key, on, off) in [
            ("auto_approve", "approve when clear", "manual approve"),
            (
                "suggest_conflicts",
                "suggest conflict fixes",
                "no conflict fixes",
            ),
            (
                "investigate_checks",
                "look into failing checks",
                "no check investigation",
            ),
        ] {
            if let Some(value) = rule[key].as_bool() {
                parts.push((if value { on } else { off }).into());
            }
        }
        if parts.is_empty() {
            "nothing".into()
        } else {
            parts.join(", ")
        }
    }

    fn short_name(entry: &Value) -> String {
        let name = Preset::text(&entry["name"]);
        if name.is_empty() {
            Preset::text(&entry["repo"])
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_string()
        } else {
            name
        }
    }

    /// A config with a team preset merged in, and what that changes. Its repos are added, or take the preset's switches
    /// where they are watched already; a repo the preset does not list stays and is only named. Returns (merged, changes).
    pub fn apply(&self, config: &Value) -> (Value, Value) {
        let preset = self.0;
        let mut merged = config.clone();
        if !merged.is_object() {
            merged = json!({});
        }
        let mut repos: Vec<Value> = merged["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e.is_object())
            .cloned()
            .collect();
        let mut host = Some(Preset::text(&merged["github_host"]))
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| "github.com".into());
        let mut settings: Vec<Value> = Vec::new();
        let preset_host = Preset::text(&preset["host"]);
        if repos.is_empty() && host.to_lowercase() != preset_host.to_lowercase() {
            settings.push(json!({"what": "GitHub host", "from": host, "to": preset_host}));
            merged["github_host"] = json!(preset_host);
            host = preset_host.clone();
        }
        let place = |entry: &Value, host: &str| {
            (
                Some(Preset::text(&entry["host"]))
                    .filter(|h| !h.is_empty())
                    .unwrap_or_else(|| host.to_string())
                    .to_lowercase(),
                Preset::text(&entry["repo"]).to_lowercase(),
            )
        };
        let mut taken: Vec<String> = repos.iter().map(Self::short_name).collect();
        let (mut listed, mut added, mut changed, mut same) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::<String>::new());
        for item in preset["repos"].as_array().into_iter().flatten() {
            let home = Some(Preset::text(&item["host"]))
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| preset_host.clone());
            let key = (
                home.to_lowercase(),
                Preset::text(&item["repo"]).to_lowercase(),
            );
            listed.push(key.clone());
            let at = repos.iter().position(|entry| place(entry, &host) == key);
            let Some(at) = at else {
                let (base, mut name, mut count) =
                    (Preset::text(&item["name"]), Preset::text(&item["name"]), 2);
                while taken.contains(&name) {
                    name = format!("{base}-{count}");
                    count += 1;
                }
                taken.push(name.clone());
                let mut entry = json!({"repo": item["repo"], "name": name});
                if item["auto_review"] != json!(true) {
                    entry["auto_review"] = json!(false);
                }
                if home.to_lowercase() != host.to_lowercase() {
                    entry["host"] = json!(home);
                }
                let mut shown = item.clone();
                shown["name"] = json!(name);
                shown["host"] = entry["host"].clone();
                added.push(shown);
                repos.push(entry);
                continue;
            };
            let entry = &mut repos[at];
            let wants = item["auto_review"] == json!(true);
            if (entry["auto_review"] != json!(false)) != wants {
                let what = format!(
                    "automatic review {}",
                    if wants { "off → on" } else { "on → off" }
                );
                if wants {
                    entry.as_object_mut().map(|map| map.remove("auto_review"));
                } else {
                    entry["auto_review"] = json!(false);
                }
                changed.push(json!({"repo": item["repo"], "name": Self::short_name(entry), "what": [what], "evidence": item["evidence"]}));
            } else {
                same.push(Self::short_name(entry));
            }
        }
        let kept: Vec<String> = repos
            .iter()
            .filter(|entry| !listed.contains(&place(entry, &host)))
            .map(Self::short_name)
            .collect();
        merged["repos"] = json!(repos);
        if let Some(hours) = preset["hours"].as_object().filter(|h| !h.is_empty()) {
            let saved = WorkingHours::of(&merged);
            let before = json!({"on": saved.on, "from": saved.from, "to": saved.to});
            let end = |key: &str| {
                hours
                    .get(key)
                    .and_then(Value::as_str)
                    .and_then(pattern::hhmm)
                    .unwrap_or_default()
            };
            let after = json!({"on": true, "from": end("from"), "to": end("to")});
            if before != after {
                settings.push(json!({"what": "Working hours", "from": Self::window_text(&before), "to": Self::window_text(&after)}));
                merged["working_hours"] = after;
                if let Some(review) = merged["auto_review"].as_object_mut() {
                    review.remove("hours");
                }
            }
        }
        if let Some(every) = preset["check_interval"].as_i64() {
            let before = merged["check_interval"].clone();
            let before = if Defaults::empty(&before) {
                json!(60)
            } else {
                before
            };
            if before != json!(every) {
                settings.push(json!({"what": "Check PRs every", "from": Self::interval_text(&before), "to": Self::interval_text(&json!(every))}));
                merged["check_interval"] = json!(every);
            }
        }
        if let Some(team) = preset["jira_team"].as_str().filter(|t| !t.is_empty()) {
            if Preset::text(&merged["jira_team"]).is_empty() {
                settings.push(json!({"what": "Jira team", "from": "none", "to": team}));
                merged["jira_team"] = json!(team);
            }
        }
        settings.extend(Self::rules(&mut merged, preset));
        (
            merged,
            json!({"added": added, "changed": changed, "same": same, "kept": kept, "settings": settings}),
        )
    }

    /// A preset's groups and rules into `merged`, adding only.
    fn rules(merged: &mut Value, preset: &Value) -> Vec<Value> {
        let mut said = Vec::new();
        let mut groups: Map<String, Value> =
            merged["groups"].as_object().cloned().unwrap_or_default();
        for (name, logins) in preset["groups"].as_object().into_iter().flatten() {
            let have: Vec<String> = groups
                .get(name)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str().map(String::from))
                .collect();
            let new: Vec<String> = logins
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str().map(String::from))
                .filter(|l| !have.iter().any(|k| k.to_lowercase() == l.to_lowercase()))
                .collect();
            if !new.is_empty() {
                let all: Vec<String> = have.iter().chain(&new).cloned().collect();
                said.push(json!({"what": format!("Group {name}"), "from": if have.is_empty() { "none".into() } else { have.join(", ") }, "to": all.join(", ")}));
                groups.insert(name.clone(), json!(all));
            }
        }
        let mut list: Vec<Value> = merged["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r.is_object())
            .cloned()
            .collect();
        let mark = |rule: &Value| {
            ["repo", "author", "group"].map(|key| Preset::text(&rule[key]).to_lowercase())
        };
        for item in preset["rules"].as_array().into_iter().flatten() {
            let place = [
                Preset::text(&item["repo"])
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string(),
                Some(Preset::text(&item["group"]))
                    .filter(|g| !g.is_empty())
                    .unwrap_or_else(|| Preset::text(&item["author"])),
            ];
            let place = place
                .iter()
                .filter(|p| !p.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" · ");
            match list.iter_mut().find(|rule| mark(rule) == mark(item)) {
                None => {
                    list.push(item.clone());
                    said.push(
                        json!({"what": format!("Rule {place}"), "from": "none", "to": Self::rule_text(item)}),
                    );
                }
                Some(found) => {
                    let keys = [
                        "review_level",
                        "auto_approve",
                        "suggest_conflicts",
                        "investigate_checks",
                    ];
                    if keys
                        .iter()
                        .any(|key| item.get(*key).is_some() && found[*key] != item[*key])
                    {
                        let before = Self::rule_text(found);
                        for key in keys.iter().filter(|key| item.get(**key).is_some()) {
                            found[*key] = item[*key].clone();
                        }
                        said.push(json!({"what": format!("Rule {place}"), "from": before, "to": Self::rule_text(found)}));
                    }
                }
            }
        }
        for (key, value) in [
            ("groups", Value::Object(groups.clone())),
            ("rules", json!(list.clone())),
        ] {
            let empty = value.as_object().is_some_and(Map::is_empty)
                || value.as_array().is_some_and(Vec::is_empty);
            match (empty, merged.as_object_mut()) {
                (true, Some(map)) => map.remove(key),
                (false, Some(map)) => map.insert(key.into(), value),
                (_, None) => None,
            };
        }
        said
    }
}
