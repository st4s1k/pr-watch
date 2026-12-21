use prw_answers::repostool::{ReposAct, ReposPress};
use prw_core::environment::Environment;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::jira::confluence;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

use crate::apply::Apply;
use crate::error::Error;
use crate::file::ConfigFile;
use crate::level::same_group_name;
use crate::presetform::Editing;
use crate::repostooltyped::ReposToolTyped;
use crate::rules::{self, Row as RuleRow};
use crate::rulesview;

const BY: &str = "window: Settings";
pub const CHANGED_OUTSIDE: &str =
    "Settings changed outside this window. Showing the new values; try again.";

pub struct ReposTool<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) git: Option<&'a dyn Git>,
    pub(crate) account: Result<&'a dyn GitHost, &'a str>,
    pub(crate) board: Option<&'a dyn TicketBoard>,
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
        ReposToolTyped(self)
            .answer_typed()
            .and_then(|answer| {
                serde_json::to_value(answer).map_err(|why| crate::Error::Json {
                    step: "settings repos encode",
                    why,
                })
            })
            .unwrap_or_else(|why| json!({"error": why.to_string()}))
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

    pub(crate) fn rules(mut rules: Value, rows: &[RuleRow]) -> Value {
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

    pub(crate) fn grid(mut grid: Value) -> Value {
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

    pub(crate) fn acts_on_page(act: &prw_answers::repostool::ReposAct) -> bool {
        use prw_answers::repostool::ReposAct;
        match act {
            ReposAct::RepoSet { .. }
            | ReposAct::RepoStop { .. }
            | ReposAct::RuleSave { .. }
            | ReposAct::RuleDrop { .. }
            | ReposAct::RuleMove { .. }
            | ReposAct::GroupSave { .. }
            | ReposAct::GroupDrop { .. }
            | ReposAct::RefsAdd { .. }
            | ReposAct::RefsDrop { .. } => true,
            ReposAct::PresetOpen { .. }
            | ReposAct::PresetSave { .. }
            | ReposAct::PresetUse { .. }
            | ReposAct::PresetDelete { .. }
            | ReposAct::RefsFetch => false,
        }
    }

    fn finished(&self, done: Done) -> (u16, Value) {
        match done {
            Ok(message) => (200, self.said(true, &message, &json!({}))),
            Err((message, errors)) => (400, self.said(false, &message, &json!(errors))),
        }
    }

    fn said(&self, ok: bool, message: &str, errors: &Value) -> Value {
        json!({"ok": ok, "message": message, "errors": errors, "view": self.answer()})
    }

    pub(crate) fn save(
        &self,
        base: &Value,
        form: &Value,
        github: bool,
        rekey: &dyn Fn(&str) -> Option<String>,
    ) -> Done {
        let apply = Apply::of(self.state_dir)
            .with_board(self.board)
            .with_base(base);
        let done = if github {
            apply.apply_typed(form, false, Some(BY), self.git, self.account)
        } else {
            apply.keep_typed(form, BY, self.git)
        };
        if done.ok {
            return Ok("Saved.".into());
        }
        let mut errors = BTreeMap::new();
        for (key, why) in done.errors {
            errors.insert(rekey(&key).unwrap_or(key), why);
        }
        let message = errors.values().cloned().collect::<Vec<_>>().join("; ");
        Err((message, errors))
    }

    fn saved(&self, raw: &Value, change: impl FnOnce(&mut Value)) -> Done {
        let mut form = raw.clone();
        change(&mut form);
        self.save(raw, &form, false, &|_| None)
    }

    pub(crate) fn repo_set_typed(&self, raw: &Value, repo: &str, key: &str, value: &str) -> Done {
        let Some(at) = Self::entry_of(raw, repo) else {
            return refused(format!("{repo} is not watched"));
        };
        let Some(detail) = Detail::of(key) else {
            return refused(format!("{key} is not a detail of a repo"));
        };
        let mut form = raw.clone();
        if let Some(entry) = form["repos"][at].as_object_mut() {
            if let Err(why) = detail.put(entry, value) {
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
        self.save(raw, &form, key == "host", &rekey)
    }

    fn repo_set(&self, raw: &Value, request: &Value) -> Done {
        self.repo_set_typed(
            raw,
            &string(request, "repo"),
            &string(request, "key"),
            &string(request, "value"),
        )
    }

    fn entry_of(raw: &Value, repo: &str) -> Option<usize> {
        raw["repos"]
            .as_array()?
            .iter()
            .position(|entry| text(&entry["repo"]) == repo)
    }

    pub(crate) fn repo_stop_typed(&self, raw: &Value, repo: &str) -> Done {
        self.saved(raw, |form| {
            if let Some(entries) = form["repos"].as_array_mut() {
                entries.retain(|entry| text(&entry["repo"]) != repo);
            }
        })
        .map(|_| format!("{repo} is no longer watched."))
    }

    fn repo_stop(&self, raw: &Value, request: &Value) -> Done {
        self.repo_stop_typed(raw, &string(request, "repo"))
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
        self.save(raw, &form, false, &rekey)
    }

    fn asked_row(request: &Value) -> Option<usize> {
        let row = request["n"].as_u64()?;
        Some(usize::try_from(row).unwrap_or(usize::MAX))
    }

    pub(crate) fn rule_save_typed(&self, raw: &Value, save: &RuleSave<'_>) -> Done {
        let mut rows = rules::listed(raw);
        let mut row = RuleRow {
            repo: save.repo.trim().to_string(),
            who: save.who.trim().trim_start_matches('@').to_string(),
            level: save.level.trim().to_string(),
            switches: [
                save.auto_approve.trim().to_string(),
                save.suggest_conflicts.trim().to_string(),
                save.investigate_checks.trim().to_string(),
            ],
            new: false,
        };
        match save.asked {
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

    fn rule_save(&self, raw: &Value, request: &Value) -> Done {
        self.rule_save_typed(
            raw,
            &RuleSave {
                asked: Self::asked_row(request),
                repo: &string(request, "repo"),
                who: &string(request, "who"),
                level: &string(request, "level"),
                auto_approve: &string(request, "auto_approve"),
                suggest_conflicts: &string(request, "suggest_conflicts"),
                investigate_checks: &string(request, "investigate_checks"),
            },
        )
    }

    pub(crate) fn rule_drop_typed(&self, raw: &Value, n: Option<usize>) -> Done {
        let mut rows = rules::listed(raw);
        let Some(n) = n.filter(|n| *n < rows.len()) else {
            return refused("no such rule".into());
        };
        rows.remove(n);
        self.rules_saved(raw, &rows)
            .map(|_| "The rule is removed.".into())
    }

    fn rule_drop(&self, raw: &Value, request: &Value) -> Done {
        self.rule_drop_typed(raw, Self::asked_row(request))
    }

    pub(crate) fn rule_move_typed(&self, raw: &Value, n: Option<usize>, up: bool) -> Done {
        let mut rows = rules::listed(raw);
        let groups = &raw["groups"];
        let Some(n) = n.filter(|n| *n < rows.len()) else {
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

    fn rule_move(&self, raw: &Value, request: &Value) -> Done {
        self.rule_move_typed(
            raw,
            Self::asked_row(request),
            string(request, "dir") == "up",
        )
    }

    pub(crate) fn group_save_typed(
        &self,
        raw: &Value,
        was: &str,
        name: &str,
        logins: &[String],
        repos: Option<&[String]>,
        default: Option<bool>,
    ) -> Done {
        let (was, name) = (was.trim(), name.trim());
        let logins: Vec<Value> = logins
            .iter()
            .map(|login| login.trim())
            .filter(|login| !login.is_empty())
            .map(|login| json!(login.trim_start_matches('@')))
            .collect();
        let mut form = raw.clone();
        let mut groups = form["groups"].as_object().cloned().unwrap_or_default();
        if !name.is_empty()
            && !same_group_name(was, name)
            && groups
                .keys()
                .any(|existing| same_group_name(existing, name))
        {
            let message = format!("a group named {name} exists");
            return Err((
                message.clone(),
                BTreeMap::from([(format!("groups.{name}"), message)]),
            ));
        }
        if !was.is_empty() && was != name {
            groups.remove(was);
            for rule in form["rules"].as_array_mut().into_iter().flatten() {
                if rule["group"] == json!(was) {
                    rule["group"] = json!(name);
                }
            }
        }
        groups.insert(name.to_string(), json!(logins));
        form["groups"] = Value::Object(groups);
        let wanted = repos.map(|list| Value::Array(list.iter().map(|r| json!(r)).collect()));
        Self::assign_repos(&mut form, was, name, wanted.as_ref());
        Self::assign_default(&mut form, was, name, default);
        self.save(raw, &form, false, &|_| None)
    }

    fn group_save(&self, raw: &Value, request: &Value) -> Done {
        let logins: Vec<String> = request["logins"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect();
        let repos: Option<Vec<String>> = request
            .get("repos")
            .and_then(Value::as_array)
            .map(|items| items.iter().map(text).collect());
        self.group_save_typed(
            raw,
            &string(request, "was"),
            &string(request, "name"),
            &logins,
            repos.as_deref(),
            request["default"].as_bool(),
        )
    }

    pub(crate) fn group_drop_typed(&self, raw: &Value, name: &str) -> Done {
        let name = name.trim();
        let mut form = raw.clone();
        if let Some(groups) = form["groups"].as_object_mut() {
            groups.remove(name);
        }
        Self::assign_repos(&mut form, name, name, Some(&json!([])));
        Self::assign_default(&mut form, name, name, Some(false));
        self.save(raw, &form, false, &|_| None)
            .map(|_| format!("{name} is removed."))
    }

    fn group_drop(&self, raw: &Value, request: &Value) -> Done {
        self.group_drop_typed(raw, &string(request, "name"))
    }

    pub(crate) fn refs_add_typed(&self, raw: &Value, folder: &str) -> Done {
        let folder = folder.trim().to_string();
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

    fn refs_add(&self, raw: &Value, request: &Value) -> Done {
        self.refs_add_typed(raw, &string(request, "folder"))
    }

    pub(crate) fn refs_drop_typed(&self, raw: &Value, folder: &str) -> Done {
        let folder = folder.trim();
        let place = |path: &str| {
            if confluence::is_url(path) {
                path.trim().trim_end_matches('/').to_string()
            } else {
                let full = ConfigFile::expand(path).to_string_lossy().into_owned();
                prw_types::hostpath::HostPath::trim_end(prw_types::System::current(), &full)
                    .to_string()
            }
        };
        let dropped = place(folder);
        self.saved(raw, |form| {
            if let Some(entries) = form["reference_repos"].as_array_mut() {
                entries.retain(|entry| entry.as_str().is_none_or(|path| place(path) != dropped));
            }
        })
        .map(|_| format!("{folder} is no longer a reference."))
    }

    fn refs_drop(&self, raw: &Value, request: &Value) -> Done {
        self.refs_drop_typed(raw, &string(request, "folder"))
    }

    fn outcome_reply(outcome: prw_answers::repostool::ReposPressOutcome) -> (u16, Value) {
        let status = outcome.status;
        (status, serde_json::to_value(outcome).unwrap_or(Value::Null))
    }

    fn refs_fetch(&self) -> (u16, Value) {
        Self::outcome_reply(ReposToolTyped(self).press_typed(&ReposPress {
            stamp: None,
            act: ReposAct::RefsFetch,
        }))
    }

    fn preset_open(&self, request: &Value) -> (u16, Value) {
        Self::outcome_reply(ReposToolTyped(self).press_typed(&ReposPress {
            stamp: None,
            act: ReposAct::PresetOpen {
                how: string(request, "how"),
                title: string(request, "title"),
            },
        }))
    }

    fn preset_save(&self, request: &Value) -> (u16, Value) {
        let editor = ReposToolTyped::editing_to_editor(&Editing::of_json(&request["editor"]));
        Self::outcome_reply(ReposToolTyped(self).press_typed(&ReposPress {
            stamp: None,
            act: ReposAct::PresetSave { editor },
        }))
    }

    fn preset_use(&self, _raw: &Value, request: &Value) -> (u16, Value) {
        Self::outcome_reply(ReposToolTyped(self).press_typed(&ReposPress {
            stamp: None,
            act: ReposAct::PresetUse {
                title: string(request, "title"),
            },
        }))
    }

    fn preset_delete(&self, request: &Value) -> (u16, Value) {
        Self::outcome_reply(ReposToolTyped(self).press_typed(&ReposPress {
            stamp: None,
            act: ReposAct::PresetDelete {
                title: string(request, "title"),
            },
        }))
    }
}

pub(crate) struct RuleSave<'a> {
    pub asked: Option<usize>,
    pub repo: &'a str,
    pub who: &'a str,
    pub level: &'a str,
    pub auto_approve: &'a str,
    pub suggest_conflicts: &'a str,
    pub investigate_checks: &'a str,
}

pub(crate) type Done = Result<String, (String, BTreeMap<String, String>)>;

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
    Err((message, BTreeMap::new()))
}

#[cfg(test)]
#[path = "tests/repostool.rs"]
mod tests;
