//! Settings › Repos & rules for the window: what it draws (`GET /api/settings/repos`) and what a press does
//! (`POST /api/settings/repos`). The page keeps these as rows of a form it saves whole; the window saves each press at
//! once, so a press names one change (a repo's switch or detail, a rule's row, a group, a team preset, the reference
//! repos), and `prw` makes the whole config of it and saves it through `Apply::apply`, the page's Save. The answer of a
//! press carries the view after it, or the rule a refused change breaks. The rows, their order and the words are the page's
//! own (`repos`, `rules`, `rulesview`, `presetform`).
use prw_core::clock;
use prw_core::config::Settings;
use prw_core::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::apply::Apply;
use crate::file::ConfigFile;
use crate::presetform::{facts, request as preset_request, Editing};
use crate::presets::Presets;
use crate::refs::{self, RefRepos};
use crate::repos;
use crate::rules::{self, Row as RuleRow};
use crate::rulesview;

/// Who a save from this tool is, in the settings log.
const BY: &str = "window: Settings";

/// The Repos & rules section of one state folder.
pub struct ReposTool<'a> {
    state_dir: &'a StateDir,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

fn string(request: &Value, key: &str) -> String {
    text(&request[key])
}

impl<'a> ReposTool<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    fn raw(&self) -> Value {
        ConfigFile::of(self.state_dir).read_or_empty()
    }

    /// `{host, review_off, repos, groups, rules, grid, presets, refs}`: everything the section draws.
    pub fn answer(&self) -> Value {
        let raw = self.raw();
        let rows = rules::listed(&raw);
        let view = rulesview::build(&raw, &rows, &Map::new());
        let host = Settings::of(self.state_dir).github_host();
        json!({
            "host": host,
            "review_off": raw["auto_review"]["on"].as_bool() == Some(false),
            "repos": repos::listed(&raw).iter().map(Self::repo).collect::<Vec<_>>(),
            "groups": Self::groups(&raw),
            "rules": Self::rules(view.rules, &rows),
            "grid": Self::grid(view.grid),
            "presets": self.presets(&host),
            "refs": self.refs(""),
        })
    }

    fn repo(row: &repos::Row) -> Value {
        json!({"repo": row.repo, "on": row.review, "name": row.short(), "host": row.host,
            "folder": row.folder, "rebase_check": row.rebase_check})
    }

    fn groups(raw: &Value) -> Value {
        json!(raw["groups"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, logins)| json!({"name": name, "logins": logins}))
            .collect::<Vec<_>>())
    }

    /// The rule rows by group as the page lists them, each with whether it moves up or down (beside a rule of its own
    /// kind), and the built-in lines under them.
    fn rules(mut rules: Value, rows: &[RuleRow]) -> Value {
        let groups = rules["groups"].as_array_mut().into_iter().flatten();
        for group in groups {
            let ranks: Vec<Value> = group["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|row| row["rank"].clone())
                .collect();
            for (at, row) in group["rows"]
                .as_array_mut()
                .into_iter()
                .flatten()
                .enumerate()
            {
                row["up"] = json!(at > 0 && ranks[at - 1] == ranks[at]);
                row["down"] = json!(ranks.get(at + 1) == Some(&ranks[at]));
            }
        }
        rules["count"] = json!(rows.len());
        rules["blank"] = rulesview::blank();
        for key in ["fresh", "next", "refused", "group_names", "logins"] {
            if let Some(map) = rules.as_object_mut() {
                map.remove(key);
            }
        }
        rules
    }

    /// The effective settings: each cell worded (`label`, with the approval when the grid does not say it once) and toned.
    fn grid(mut grid: Value) -> Value {
        let approve = grid["approve"].as_str().map(String::from);
        let mut asks = false;
        for row in grid["cells"].as_array_mut().into_iter().flatten() {
            for cell in row.as_array_mut().into_iter().flatten() {
                let level = text(&cell["level"]);
                let tone = ["full", "comments"]
                    .into_iter()
                    .find(|kept| *kept == level)
                    .unwrap_or("off");
                asks |= level == "ask";
                let mut label = text(&cell["text"]);
                if level == "full" && cell["auto"] == json!(true) && approve.is_none() {
                    let word = if cell["approve"] == json!(true) {
                        "auto"
                    } else {
                        "manual"
                    };
                    label = format!("{label} · {word} approve");
                }
                cell["label"] = json!(label);
                cell["tone"] = json!(tone);
            }
        }
        let mut legend = vec![
            json!({"tone": "full", "word": "Full review"}),
            json!({"tone": "comments", "word": "Comments only"}),
            json!({"tone": "off", "word": "Not reviewed"}),
        ];
        if asks {
            legend.push(json!({"tone": "off", "word": "Only when you ask"}));
        }
        grid["legend"] = json!(legend);
        grid["note"] = json!(approve.map(|word| format!("approval: {word} everywhere")));
        grid
    }

    fn presets(&self, host: &str) -> Value {
        let listed = Presets::of(self.state_dir).answer();
        let items: Vec<Value> = listed["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|preset| json!({"title": preset["title"], "facts": facts(preset, host)}))
            .collect();
        let broken = listed["error"]
            .as_str()
            .map(|why| format!("Your presets are not shown: {why}"));
        json!({"items": items, "broken": broken})
    }

    /// Each reference repo's line (when it was fetched and what it reads), and `said` of the last Fetch now.
    fn refs(&self, said: &str) -> Value {
        let now = clock::now();
        let rows: Vec<Value> = RefRepos::of(self.state_dir)
            .status()
            .iter()
            .map(|record| {
                json!({"name": record["name"], "path": record["path"], "line": refs::line(record, now),
                    "bad": !record["error"].is_null()})
            })
            .collect();
        json!({"rows": rows, "said": said})
    }

    /// One press: `{do: "repo.set" | "repo.stop" | "rule.save" | "rule.drop" | "rule.move" | "group.save" | "group.drop" |
    /// "preset.open" | "preset.save" | "preset.use" | "preset.delete" | "refs.save" | "refs.fetch", ...}`. The answer is the
    /// status code and `{ok, message, errors, view}`.
    pub fn press(&self, request: &Value) -> (u16, Value) {
        let raw = self.raw();
        let word = string(request, "do");
        let Some(act) = Act::of(&word) else {
            let done = refused(format!("not a press: {word}"));
            return self.finished(done);
        };
        let done = match act {
            Act::RepoSet => self.repo_set(&raw, request),
            Act::RepoStop => self.repo_stop(&raw, request),
            Act::RuleSave => self.rule_save(&raw, request),
            Act::RuleDrop => self.rule_drop(&raw, request),
            Act::RuleMove => self.rule_move(&raw, request),
            Act::GroupSave => self.group_save(&raw, request),
            Act::GroupDrop => self.group_drop(&raw, request),
            Act::PresetOpen => return self.preset_open(request),
            Act::PresetSave => return self.preset_save(request),
            Act::PresetUse => return self.preset_use(&raw, request),
            Act::PresetDelete => return self.preset_delete(request),
            Act::RefsSave => self.refs_save(&raw, request),
            Act::RefsFetch => return self.refs_fetch(),
        };
        self.finished(done)
    }

    /// The status code and answer of a press that made a `Done`.
    fn finished(&self, done: Done) -> (u16, Value) {
        match done {
            Ok(message) => (200, self.said(true, &message, json!({}))),
            Err((message, errors)) => (400, self.said(false, &message, errors)),
        }
    }

    /// What a press answers: whether it was done, its words, what broke by key and the view after it.
    fn said(&self, ok: bool, message: &str, errors: Value) -> Value {
        json!({"ok": ok, "message": message, "errors": errors, "view": self.answer()})
    }

    /// `form` saved as Save saves it (GitHub asked only when `github`): Ok with what was done, or the words of what broke and
    /// every error by key, `rekey` naming a key the window knows (a rule by its place, a repo by its name).
    fn save(&self, form: &Value, github: bool, rekey: &dyn Fn(&str) -> Option<String>) -> Done {
        let apply = Apply::of(self.state_dir);
        let done = if github {
            apply.apply(form, false, false, Some(BY))
        } else {
            apply.keep(form, BY)
        };
        if done["ok"] == json!(true) {
            return Ok("Saved.".into());
        }
        let mut errors = Map::new();
        for (key, why) in done["errors"].as_object().into_iter().flatten() {
            errors.insert(rekey(key).unwrap_or_else(|| key.clone()), why.clone());
        }
        let message = errors
            .values()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("; ");
        Err((message, Value::Object(errors)))
    }

    /// Saves the config `raw` with `change` made, GitHub asked nothing.
    fn saved(&self, raw: &Value, change: impl FnOnce(&mut Value)) -> Done {
        let mut form = raw.clone();
        change(&mut form);
        self.save(&form, false, &|_| None)
    }

    fn repo_set(&self, raw: &Value, request: &Value) -> Done {
        let (repo, key, value) = (
            string(request, "repo"),
            string(request, "key"),
            string(request, "value"),
        );
        let mut rows = repos::listed(raw);
        let Some(row) = rows.iter_mut().find(|row| row.repo == repo) else {
            return refused(format!("{repo} is not watched"));
        };
        let Some(detail) = Detail::of(&key) else {
            return refused(format!("{key} is not a detail of a repo"));
        };
        match detail {
            Detail::AutoReview => row.review = value == "true",
            Detail::Name => row.name = value,
            Detail::Host => row.host = value,
            Detail::Folder => row.folder = value,
            Detail::RebaseCheck => row.rebase_check = value,
        }
        let mut form = raw.clone();
        form["repos"] = repos::config_repos(&rows, &raw["repos"]);
        let names: Vec<String> = rows.iter().map(|row| row.repo.clone()).collect();
        let rekey = |key: &str| {
            let at: usize = key
                .strip_prefix("repos.")?
                .split('.')
                .next()?
                .parse()
                .ok()?;
            names.get(at).map(|name| format!("repos.{name}"))
        };
        // a host is the one detail GitHub is asked about
        self.save(&form, key == "host", &rekey)
    }

    fn repo_stop(&self, raw: &Value, request: &Value) -> Done {
        let repo = string(request, "repo");
        let rows: Vec<repos::Row> = repos::listed(raw)
            .into_iter()
            .filter(|row| row.repo != repo)
            .collect();
        self.saved(raw, |form| {
            form["repos"] = repos::config_repos(&rows, &raw["repos"]);
        })
        .map(|_| format!("{repo} is no longer watched."))
    }

    fn rule_row(request: &Value) -> RuleRow {
        let switch = |key: &str| string(request, key);
        RuleRow {
            repo: string(request, "repo"),
            who: string(request, "who").trim_start_matches('@').to_string(),
            level: string(request, "level"),
            switches: [
                switch("auto_approve"),
                switch("suggest_conflicts"),
                switch("investigate_checks"),
            ],
            new: false,
        }
    }

    /// Saves `rows` as the rules, the way the page's Save does; an error of a rule names its row.
    fn rules_saved(&self, raw: &Value, rows: &[RuleRow]) -> Done {
        let listed = rules::config_rules(rows, &raw["groups"]);
        let mut form = raw.clone();
        form["rules"] = json!(listed
            .iter()
            .map(|(rule, _)| rule.clone())
            .collect::<Vec<_>>());
        let rekey = |key: &str| {
            let at: usize = key.strip_prefix("rules.")?.parse().ok()?;
            listed.get(at).map(|(_, row)| format!("rules.{row}"))
        };
        self.save(&form, false, &rekey)
    }

    /// A rule row set (`n` its place in the list, none for a new one on top of its kind).
    fn rule_save(&self, raw: &Value, request: &Value) -> Done {
        let mut rows = rules::listed(raw);
        let mut row = Self::rule_row(request);
        match request["n"].as_u64().map(|n| n as usize) {
            Some(n) if n < rows.len() => rows[n] = row,
            _ => {
                row.new = true;
                rows.insert(0, row);
            }
        }
        // a row that stands alone and says nothing is no rule yet: it waits in the window
        let named = |row: &RuleRow| {
            !(row.repo.is_empty()
                && row.who.is_empty()
                && row.level.is_empty()
                && row.switches.iter().all(String::is_empty))
        };
        if !rows.iter().any(named) && rows.len() == 1 {
            return Ok("Nothing to save yet.".into());
        }
        self.rules_saved(raw, &rows)
    }

    fn rule_drop(&self, raw: &Value, request: &Value) -> Done {
        let mut rows = rules::listed(raw);
        let Some(n) = request["n"]
            .as_u64()
            .map(|n| n as usize)
            .filter(|n| *n < rows.len())
        else {
            return refused("no such rule".into());
        };
        rows.remove(n);
        self.rules_saved(raw, &rows)
            .map(|_| "The rule is removed.".into())
    }

    /// A rule one place up or down, beside a rule of its own kind: a higher one wins.
    fn rule_move(&self, raw: &Value, request: &Value) -> Done {
        let mut rows = rules::listed(raw);
        let groups = &raw["groups"];
        let up = string(request, "dir") == "up";
        let Some(n) = request["n"]
            .as_u64()
            .map(|n| n as usize)
            .filter(|n| *n < rows.len())
        else {
            return refused("no such rule".into());
        };
        let other = if up { n.checked_sub(1) } else { Some(n + 1) };
        let Some(other) = other.filter(|o| *o < rows.len()) else {
            return refused("it stands at the end of its kind".into());
        };
        if rows[n].rank(groups) != rows[other].rank(groups) {
            return refused("a rule only moves among rules of its kind".into());
        }
        rows.swap(n, other);
        self.rules_saved(raw, &rows).map(|_| "Moved.".into())
    }

    /// A group saved: `was` its name before ("" for a new one), `name` and `logins` now. A rule that named it follows a rename.
    fn group_save(&self, raw: &Value, request: &Value) -> Done {
        let (was, name) = (string(request, "was"), string(request, "name"));
        let logins: Vec<Value> = request["logins"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .filter(|login| !login.is_empty())
            .map(|login| json!(login.trim_start_matches('@')))
            .collect();
        let mut form = raw.clone();
        let mut groups = form["groups"].as_object().cloned().unwrap_or_default();
        if !was.is_empty() && was != name {
            groups.remove(&was);
            for rule in form["rules"].as_array_mut().into_iter().flatten() {
                if rule["group"] == json!(was) {
                    rule["group"] = json!(name);
                }
            }
        }
        groups.insert(name.clone(), json!(logins));
        form["groups"] = Value::Object(groups);
        self.save(&form, false, &|_| None)
    }

    fn group_drop(&self, raw: &Value, request: &Value) -> Done {
        let name = string(request, "name");
        let mut form = raw.clone();
        if let Some(groups) = form["groups"].as_object_mut() {
            groups.remove(&name);
        }
        self.save(&form, false, &|_| None)
            .map(|_| format!("{name} is removed."))
    }

    fn refs_save(&self, raw: &Value, request: &Value) -> Done {
        let lines: Vec<Value> = string(request, "text")
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| json!(line))
            .collect();
        self.saved(raw, |form| form["reference_repos"] = json!(lines))
    }

    fn refs_fetch(&self) -> (u16, Value) {
        let done = RefRepos::of(self.state_dir).fetch_now();
        let message = text(&done["message"]);
        let ok = done["ok"] == json!(true);
        (
            if ok { 200 } else { 500 },
            json!({"ok": ok, "message": message, "errors": {}, "view": self.answer()}),
        )
    }

    /// The editor a press opens, `how` being `edit`, `copy`, `blank` or `config` of the preset `title`.
    fn preset_open(&self, request: &Value) -> (u16, Value) {
        let opened =
            Presets::of(self.state_dir).open(&string(request, "how"), &string(request, "title"));
        match opened {
            Some(editor) => (
                200,
                json!({"ok": true, "message": "", "errors": {}, "editor": editor.json(), "view": self.answer()}),
            ),
            None => (404, self.said(false, "No such preset.", json!({}))),
        }
    }

    /// The editor saved. A refused one keeps its fields, and a conflict (another window changed the preset) says so and
    /// takes the new base, so the next Save goes over it.
    fn preset_save(&self, request: &Value) -> (u16, Value) {
        let mut editing = Editing::of_json(&request["editor"]);
        let host = Settings::of(self.state_dir).github_host();
        let done = Presets::of(self.state_dir).save(&host, &preset_request(&editing));
        let message = text(&done["message"]);
        if done["ok"] == json!(true) {
            return (200, self.said(true, &message, json!({})));
        }
        let conflict = text(&done["conflict"]);
        if conflict == "changed" || conflict == "gone" {
            editing.base.clear();
        }
        if conflict == "gone" {
            editing.was.clear();
        }
        let words = if conflict.is_empty() {
            message
        } else {
            format!("{message}. Save again to keep yours.")
        };
        let mut said = self.said(false, &words, done["errors"].clone());
        said["editor"] = editing.json();
        (400, said)
    }

    /// Use a team preset: its repos are added and take its switches, saved like any save. Undo last save puts it back.
    fn preset_use(&self, raw: &Value, request: &Value) -> (u16, Value) {
        let title = string(request, "title");
        let presets = Presets::of(self.state_dir);
        let preview = presets.preview(&json!({"title": title, "config": raw}));
        if preview["ok"] != json!(true) {
            let message = text(&preview["message"]);
            return (400, self.said(false, &message, json!({})));
        }
        let note = Presets::said(&title, &preview["changes"]);
        match self.save(&preview["config"], true, &|_| None) {
            Ok(_) => (200, self.said(true, &note, json!({}))),
            Err((message, errors)) => (400, self.said(false, &message, errors)),
        }
    }

    fn preset_delete(&self, request: &Value) -> (u16, Value) {
        let done = Presets::of(self.state_dir).delete(&json!({"title": string(request, "title")}));
        let ok = done["ok"] == json!(true);
        (
            if ok { 200 } else { 400 },
            self.said(ok, &text(&done["message"]), json!({})),
        )
    }
}

type Done = Result<String, (String, Value)>;

/// The presses of the section, by the word the window sends.
enum Act {
    RepoSet,
    RepoStop,
    RuleSave,
    RuleDrop,
    RuleMove,
    GroupSave,
    GroupDrop,
    PresetOpen,
    PresetSave,
    PresetUse,
    PresetDelete,
    RefsSave,
    RefsFetch,
}

impl Act {
    fn of(word: &str) -> Option<Act> {
        Some(match word {
            "repo.set" => Act::RepoSet,
            "repo.stop" => Act::RepoStop,
            "rule.save" => Act::RuleSave,
            "rule.drop" => Act::RuleDrop,
            "rule.move" => Act::RuleMove,
            "group.save" => Act::GroupSave,
            "group.drop" => Act::GroupDrop,
            "preset.open" => Act::PresetOpen,
            "preset.save" => Act::PresetSave,
            "preset.use" => Act::PresetUse,
            "preset.delete" => Act::PresetDelete,
            "refs.save" => Act::RefsSave,
            "refs.fetch" => Act::RefsFetch,
            _ => return None,
        })
    }
}

/// The details of a repo a press may set.
enum Detail {
    AutoReview,
    Name,
    Host,
    Folder,
    RebaseCheck,
}

impl Detail {
    fn of(key: &str) -> Option<Detail> {
        Some(match key {
            "auto_review" => Detail::AutoReview,
            "name" => Detail::Name,
            "host" => Detail::Host,
            "folder" => Detail::Folder,
            "rebase_check" => Detail::RebaseCheck,
            _ => return None,
        })
    }
}

fn refused(message: String) -> Done {
    Err((message, json!({})))
}

#[cfg(test)]
#[path = "tests/repostool.rs"]
mod tests;
