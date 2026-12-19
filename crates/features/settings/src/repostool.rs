use prw_core::config::Settings;
use prw_core::environment::Environment;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::jira::confluence;
use prw_core::ticketboard::TicketBoard;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::apply::Apply;
use crate::error::Error;
use crate::file::ConfigFile;
use crate::presetform::{facts, request as preset_request, Editing};
use crate::presets::Presets;
use crate::refcommits::RefCommits;
use crate::refs::{self, RefRepos};
use crate::repos;
use crate::rules::{self, Row as RuleRow};
use crate::rulesview;

const BY: &str = "window: Settings";
pub const CHANGED_OUTSIDE: &str =
    "Settings changed outside this window. Showing the new values; try again.";

pub struct ReposTool<'a> {
    state_dir: &'a StateDir,
    git: Option<&'a dyn Git>,
    account: Result<&'a dyn GitHost, &'a str>,
    board: Option<&'a dyn TicketBoard>,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").trim().to_string()
}

fn string(request: &Value, key: &str) -> String {
    text(&request[key])
}

impl<'a> ReposTool<'a> {
    pub fn of(
        state_dir: &'a StateDir,
        git: Option<&'a dyn Git>,
        account: Result<&'a dyn GitHost, &'a str>,
    ) -> Self {
        Self {
            state_dir,
            git,
            account,
            board: None,
        }
    }

    #[must_use]
    pub fn with_board(mut self, board: Option<&'a dyn TicketBoard>) -> Self {
        self.board = board;
        self
    }

    pub fn answer(&self) -> Value {
        let (stamp, raw) = ConfigFile::of(self.state_dir).read_or_empty_stamped();
        let rows = rules::listed(&raw);
        let view = rulesview::build(&raw, &rows, &Map::new());
        let host = Settings::of(self.state_dir).github_host();
        json!({
            "stamp": stamp,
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
            "folder": row.folder, "rebase_check": row.rebase_check, "environments": row.environments})
    }

    fn groups(raw: &Value) -> Value {
        json!(raw["groups"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, logins)| {
                let repos: Vec<&Value> = raw["repos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|entry| entry["reviewer_group"].as_str() == Some(name))
                    .map(|entry| &entry["repo"])
                    .collect();
                let default = raw["default_reviewer_group"].as_str() == Some(name);
                json!({"name": name, "logins": logins, "repos": repos, "default": default})
            })
            .collect::<Vec<_>>())
    }

    fn assign_repos(form: &mut Value, was: &str, name: &str, wanted: Option<&Value>) {
        let wanted = wanted.and_then(Value::as_array);
        for entry in form["repos"].as_array_mut().into_iter().flatten() {
            let own = text(&entry["reviewer_group"]);
            let was_in = !own.is_empty() && (own == was || own == name);
            let now_in = wanted.map_or(was_in, |repos| repos.contains(&entry["repo"]));
            if now_in {
                entry["reviewer_group"] = json!(name);
            } else if was_in {
                entry["reviewer_group"] = json!("");
            }
        }
    }

    fn assign_default(form: &mut Value, was: &str, name: &str, wanted: Option<bool>) {
        let own = text(&form["default_reviewer_group"]);
        let was_default = !own.is_empty() && (own == was || own == name);
        let now_default = wanted.unwrap_or(was_default);
        if now_default {
            form["default_reviewer_group"] = json!(name);
        } else if was_default {
            form["default_reviewer_group"] = json!("");
        }
    }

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

    pub fn press(&self, request: &Value) -> (u16, Value) {
        let (stamp, raw) = ConfigFile::of(self.state_dir).read_or_empty_stamped();
        let word = string(request, "do");
        let Some(act) = Act::of(&word) else {
            let done = refused(format!("not a press: {word}"));
            return self.finished(done);
        };
        let seen = request["stamp"].as_str();
        if act.acts_on_page() && seen.is_some_and(|seen| seen != stamp) {
            return (409, self.said(false, CHANGED_OUTSIDE, &json!({})));
        }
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
            Act::RefsAdd => self.refs_add(&raw, request),
            Act::RefsDrop => self.refs_drop(&raw, request),
            Act::RefsFetch => return self.refs_fetch(),
        };
        self.finished(done)
    }

    fn finished(&self, done: Done) -> (u16, Value) {
        match done {
            Ok(message) => (200, self.said(true, &message, &json!({}))),
            Err((message, errors)) => (400, self.said(false, &message, &errors)),
        }
    }

    fn said(&self, ok: bool, message: &str, errors: &Value) -> Value {
        json!({"ok": ok, "message": message, "errors": errors, "view": self.answer()})
    }

    fn save(&self, form: &Value, github: bool, rekey: &dyn Fn(&str) -> Option<String>) -> Done {
        let apply = Apply::of(self.state_dir).with_board(self.board);
        let done = if github {
            apply.apply(form, false, Some(BY), self.git, self.account)
        } else {
            apply.keep(form, BY, self.git)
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
        let Some(at) = Self::entry_of(raw, &repo) else {
            return refused(format!("{repo} is not watched"));
        };
        let Some(detail) = Detail::of(&key) else {
            return refused(format!("{key} is not a detail of a repo"));
        };
        let mut form = raw.clone();
        if let Some(entry) = form["repos"][at].as_object_mut() {
            if let Err(why) = detail.put(entry, &value) {
                return refused(why.to_string());
            }
        }
        let names: Vec<String> = raw["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|entry| text(&entry["repo"]))
            .collect();
        let rekey = |key: &str| {
            let at: usize = key
                .strip_prefix("repos.")?
                .split('.')
                .next()?
                .parse()
                .ok()?;
            names.get(at).map(|name| format!("repos.{name}"))
        };
        self.save(&form, key == "host", &rekey)
    }

    fn entry_of(raw: &Value, repo: &str) -> Option<usize> {
        raw["repos"]
            .as_array()?
            .iter()
            .position(|entry| text(&entry["repo"]) == repo)
    }

    fn repo_stop(&self, raw: &Value, request: &Value) -> Done {
        let repo = string(request, "repo");
        self.saved(raw, |form| {
            if let Some(entries) = form["repos"].as_array_mut() {
                entries.retain(|entry| text(&entry["repo"]) != repo);
            }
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

    fn asked_row(request: &Value) -> Option<usize> {
        let row = request["n"].as_u64()?;
        Some(usize::try_from(row).unwrap_or(usize::MAX))
    }

    fn rule_save(&self, raw: &Value, request: &Value) -> Done {
        let mut rows = rules::listed(raw);
        let mut row = Self::rule_row(request);
        match Self::asked_row(request) {
            Some(n) if n < rows.len() => rows[n] = row,
            _ => {
                row.new = true;
                rows.insert(0, row);
            }
        }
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
        let Some(n) = Self::asked_row(request).filter(|n| *n < rows.len()) else {
            return refused("no such rule".into());
        };
        rows.remove(n);
        self.rules_saved(raw, &rows)
            .map(|_| "The rule is removed.".into())
    }

    fn rule_move(&self, raw: &Value, request: &Value) -> Done {
        let mut rows = rules::listed(raw);
        let groups = &raw["groups"];
        let up = string(request, "dir") == "up";
        let Some(n) = Self::asked_row(request).filter(|n| *n < rows.len()) else {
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
        Self::assign_repos(&mut form, &was, &name, request.get("repos"));
        Self::assign_default(&mut form, &was, &name, request["default"].as_bool());
        self.save(&form, false, &|_| None)
    }

    fn group_drop(&self, raw: &Value, request: &Value) -> Done {
        let name = string(request, "name");
        let mut form = raw.clone();
        if let Some(groups) = form["groups"].as_object_mut() {
            groups.remove(&name);
        }
        Self::assign_repos(&mut form, &name, &name, Some(&json!([])));
        Self::assign_default(&mut form, &name, &name, Some(false));
        self.save(&form, false, &|_| None)
            .map(|_| format!("{name} is removed."))
    }

    fn refs_add(&self, raw: &Value, request: &Value) -> Done {
        let folder = string(request, "folder").trim().to_string();
        self.saved(raw, |form| {
            let mut listed = form["reference_repos"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            listed.push(json!(folder));
            form["reference_repos"] = json!(listed);
        })
        .map(|_| format!("{folder} is a reference now."))
    }

    fn refs_drop(&self, raw: &Value, request: &Value) -> Done {
        let folder = string(request, "folder");
        let place = |path: &str| {
            if confluence::is_url(path) {
                path.trim().trim_end_matches('/').to_string()
            } else {
                let full = ConfigFile::expand(path).to_string_lossy().into_owned();
                full.trim_end_matches('/').to_string()
            }
        };
        let dropped = place(&folder);
        self.saved(raw, |form| {
            if let Some(entries) = form["reference_repos"].as_array_mut() {
                entries.retain(|entry| entry.as_str().is_none_or(|path| place(path) != dropped));
            }
        })
        .map(|_| format!("{folder} is no longer a reference."))
    }

    fn refs_fetch(&self) -> (u16, Value) {
        let done = RefCommits::of(self.state_dir, self.git)
            .with_board(self.board)
            .fetch_now();
        let message = text(&done["message"]);
        let ok = done["ok"] == json!(true);
        (
            if ok { 200 } else { 500 },
            json!({"ok": ok, "message": message, "errors": {}, "view": self.answer()}),
        )
    }

    fn preset_open(&self, request: &Value) -> (u16, Value) {
        let opened =
            Presets::of(self.state_dir).open(&string(request, "how"), &string(request, "title"));
        match opened {
            Some(editor) => (
                200,
                json!({"ok": true, "message": "", "errors": {}, "editor": editor.json(), "view": self.answer()}),
            ),
            None => (404, self.said(false, "No such preset.", &json!({}))),
        }
    }

    fn preset_save(&self, request: &Value) -> (u16, Value) {
        let mut editing = Editing::of_json(&request["editor"]);
        let host = Settings::of(self.state_dir).github_host();
        let done = Presets::of(self.state_dir).save(&host, &preset_request(&editing));
        let message = text(&done["message"]);
        if done["ok"] == json!(true) {
            return (200, self.said(true, &message, &json!({})));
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
        let mut said = self.said(false, &words, &done["errors"]);
        said["editor"] = editing.json();
        (400, said)
    }

    fn preset_use(&self, raw: &Value, request: &Value) -> (u16, Value) {
        let title = string(request, "title");
        let presets = Presets::of(self.state_dir);
        let preview = presets.preview(&json!({"title": title, "config": raw}));
        if preview["ok"] != json!(true) {
            let message = text(&preview["message"]);
            return (400, self.said(false, &message, &json!({})));
        }
        let note = Presets::said(&title, &preview["changes"]);
        match self.save(&preview["config"], true, &|_| None) {
            Ok(_) => (200, self.said(true, &note, &json!({}))),
            Err((message, errors)) => (400, self.said(false, &message, &errors)),
        }
    }

    fn preset_delete(&self, request: &Value) -> (u16, Value) {
        let done = Presets::of(self.state_dir).delete(&json!({"title": string(request, "title")}));
        let ok = done["ok"] == json!(true);
        (
            if ok { 200 } else { 400 },
            self.said(ok, &text(&done["message"]), &json!({})),
        )
    }
}

type Done = Result<String, (String, Value)>;

#[derive(PartialEq)]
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
    RefsAdd,
    RefsDrop,
    RefsFetch,
}

const OFF_PAGE: &[Act] = &[
    Act::PresetOpen,
    Act::PresetSave,
    Act::PresetUse,
    Act::PresetDelete,
    Act::RefsFetch,
];

impl Act {
    fn acts_on_page(&self) -> bool {
        !OFF_PAGE.contains(self)
    }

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
            "refs.add" => Act::RefsAdd,
            "refs.drop" => Act::RefsDrop,
            "refs.fetch" => Act::RefsFetch,
            _ => return None,
        })
    }
}

enum Detail {
    AutoReview,
    Name,
    Host,
    Folder,
    RebaseCheck,
    Environments,
}

impl Detail {
    fn of(key: &str) -> Option<Detail> {
        Some(match key {
            "auto_review" => Detail::AutoReview,
            "name" => Detail::Name,
            "host" => Detail::Host,
            "folder" => Detail::Folder,
            "rebase_check" => Detail::RebaseCheck,
            "environments" => Detail::Environments,
            _ => return None,
        })
    }

    fn put(&self, entry: &mut Map<String, Value>, value: &str) -> Result<(), Error> {
        match self {
            Detail::Environments => return Self::put_environments(entry, value),
            Detail::AutoReview => entry.insert("auto_review".into(), json!(value == "true")),
            Detail::Name => entry.insert("name".into(), json!(value)),
            Detail::Host => entry.insert("host".into(), json!(value)),
            Detail::Folder => entry.insert("folder".into(), json!(value)),
            Detail::RebaseCheck => {
                let mut rebase = entry
                    .get("auto_rebase")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                rebase.insert("check".into(), json!(value));
                entry.insert("auto_rebase".into(), Value::Object(rebase))
            }
        };
        Ok(())
    }

    fn put_environments(entry: &mut Map<String, Value>, value: &str) -> Result<(), Error> {
        let mut found = Vec::new();
        for (at, line) in value.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let one = Environment::of_line(line)
                .map_err(|why| Error::Refused(format!("line {}: {why}", at + 1)))?;
            found.push(one.json());
        }
        if found.is_empty() {
            entry.remove("environments");
        } else {
            entry.insert("environments".into(), Value::Array(found));
        }
        Ok(())
    }
}

fn refused(message: String) -> Done {
    Err((message, json!({})))
}

#[cfg(test)]
#[path = "tests/repostool.rs"]
mod tests;
