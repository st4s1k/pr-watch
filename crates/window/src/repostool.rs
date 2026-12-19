use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::reponames::RepoNames;
use crate::rulenames::RuleNames;
use crate::toolfeed::{Feed, Presses};
use crate::toolparts::ToolEdits;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RepoRow {
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub host: String,
    #[serde(deserialize_with = "null_default")]
    pub folder: String,
    #[serde(deserialize_with = "null_default")]
    pub rebase_check: String,
    #[serde(deserialize_with = "null_default")]
    pub environments: String,
    #[serde(skip)]
    pub names: RepoNames,
}

impl RepoRow {
    fn named<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Self>, D::Error> {
        let mut repos: Vec<Self> = null_default(from)?;
        for repo in &mut repos {
            repo.names = RepoNames::of(&repo.repo);
        }
        Ok(repos)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub logins: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub default: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(deserialize_with = "null_default")]
    pub v: String,
    #[serde(deserialize_with = "null_default")]
    pub l: String,
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
}

impl AsRef<str> for Choice {
    fn as_ref(&self) -> &str {
        &self.l
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RuleSwitch {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub choices: Vec<Choice>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Found {
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RuleRow {
    #[serde(deserialize_with = "null_default")]
    pub n: usize,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub who: String,
    #[serde(deserialize_with = "null_default")]
    pub level: String,
    #[serde(deserialize_with = "null_default")]
    pub levels: Vec<Choice>,
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<RuleSwitch>,
    #[serde(deserialize_with = "null_default")]
    pub found: Vec<Found>,
    #[serde(deserialize_with = "null_default")]
    pub error: String,
    #[serde(deserialize_with = "null_default")]
    pub hidden: bool,
    #[serde(deserialize_with = "null_default")]
    pub up: bool,
    #[serde(deserialize_with = "null_default")]
    pub down: bool,
    #[serde(skip)]
    pub names: RuleNames,
}

impl RuleRow {
    fn named<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Self>, D::Error> {
        let mut rows: Vec<Self> = null_default(from)?;
        for row in &mut rows {
            row.names = RuleNames::of(row);
        }
        Ok(rows)
    }

    pub fn switch(&self, key: &str) -> &str {
        self.switches
            .iter()
            .find(|switch| switch.key == key)
            .and_then(|switch| switch.choices.iter().find(|choice| choice.on))
            .map_or("", |choice| choice.v.as_str())
    }

    pub fn uses(&self, key: &str) -> bool {
        !self.hidden && (key != "auto_approve" || self.level != "comments")
    }

    pub fn verb(&self) -> &'static str {
        if self.level == "none" {
            "are"
        } else if self.level == "ask" {
            "are reviewed"
        } else {
            "get"
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RuleGroup {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub line: String,
    #[serde(deserialize_with = "RuleRow::named")]
    pub rows: Vec<RuleRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FixedLine {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub verb: String,
    #[serde(deserialize_with = "null_default")]
    pub level: String,
    #[serde(deserialize_with = "null_default")]
    pub source: String,
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<FixedSwitch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FixedSwitch {
    pub word: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Fixed {
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<FixedLine>,
    #[serde(deserialize_with = "null_default")]
    pub everyone: FixedLine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Blank {
    #[serde(deserialize_with = "null_default")]
    pub levels: Vec<Choice>,
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<RuleSwitch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Rules {
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<RuleGroup>,
    #[serde(deserialize_with = "null_default")]
    pub fixed: Fixed,
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub authors: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub blank: Blank,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cell {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: String,
    #[serde(rename = "where", deserialize_with = "null_default")]
    pub place: String,
    #[serde(deserialize_with = "null_default")]
    pub decided: String,
    #[serde(deserialize_with = "null_default")]
    pub over: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Column {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub members: Vec<String>,
    pub count: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LegendKey {
    pub tone: String,
    pub word: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Grid {
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub columns: Vec<Column>,
    #[serde(deserialize_with = "null_default")]
    pub cells: Vec<Vec<Cell>>,
    #[serde(deserialize_with = "null_default")]
    pub legend: Vec<LegendKey>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PresetItem {
    pub title: String,
    pub facts: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Presets {
    #[serde(deserialize_with = "null_default")]
    pub items: Vec<PresetItem>,
    pub broken: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RefRow {
    pub name: String,
    pub path: String,
    pub line: String,
    pub bad: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Refs {
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<RefRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReposAnswer {
    #[serde(deserialize_with = "null_default")]
    pub stamp: String,
    #[serde(deserialize_with = "null_default")]
    pub host: String,
    #[serde(deserialize_with = "null_default")]
    pub review_off: bool,
    #[serde(deserialize_with = "RepoRow::named")]
    pub repos: Vec<RepoRow>,
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<Group>,
    #[serde(deserialize_with = "null_default")]
    pub rules: Rules,
    #[serde(deserialize_with = "null_default")]
    pub grid: Grid,
    #[serde(deserialize_with = "null_default")]
    pub presets: Presets,
    #[serde(deserialize_with = "null_default")]
    pub refs: Refs,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetEditor {
    pub heading: String,
    pub was: String,
    pub base: String,
    pub carry: String,
    pub title: String,
    pub host: String,
    pub jira_team: String,
    pub hours_from: String,
    pub hours_to: String,
    pub check_interval: String,
    pub repos: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleDraft {
    pub repo: String,
    pub who: String,
    pub level: String,
    pub auto_approve: String,
    pub suggest_conflicts: String,
    pub investigate_checks: String,
}

impl RuleDraft {
    pub fn set_switch(&mut self, key: &str, value: String) {
        if key == "auto_approve" {
            self.auto_approve = value;
        } else if key == "suggest_conflicts" {
            self.suggest_conflicts = value;
        } else {
            self.investigate_checks = value;
        }
    }

    pub fn switch(&self, key: &str) -> &str {
        if key == "auto_approve" {
            &self.auto_approve
        } else if key == "suggest_conflicts" {
            &self.suggest_conflicts
        } else {
            &self.investigate_checks
        }
    }

    pub fn press(&self) -> Value {
        json!({"do": "rule.save", "repo": self.repo, "who": self.who, "level": self.level,
            "auto_approve": self.auto_approve, "suggest_conflicts": self.suggest_conflicts,
            "investigate_checks": self.investigate_checks})
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupEditor {
    pub was: String,
    pub name: String,
    pub logins: Vec<String>,
    pub typing: String,
    pub repos: Vec<String>,
    pub default: bool,
}

impl GroupEditor {
    pub fn take_typed(&mut self) {
        let login = self.typing.trim().trim_start_matches('@').to_string();
        if !login.is_empty() && !self.logins.contains(&login) {
            self.logins.push(login);
        }
        self.typing.clear();
    }

    pub fn press(&self) -> Value {
        json!({"do": "group.save", "was": self.was, "name": self.name, "logins": self.logins,
            "repos": self.repos, "default": self.default})
    }
}

#[derive(Default)]
pub struct ReposState {
    pub feed: Feed<ReposAnswer>,
    pub presses: Presses,
    pub drafts: BTreeMap<String, String>,
    pub edits: ToolEdits,
    pub new_rule: Option<RuleDraft>,
    pub sent_rule: Option<RuleDraft>,
    pub stopping: Option<String>,
    pub dropping: Option<String>,
    pub group: Option<GroupEditor>,
    pub preset: Option<PresetEditor>,
    pub deleting: Option<String>,
    pub preset_errors: BTreeMap<String, String>,
    pub changed: bool,
}

const ADDRESS: &str = "/api/settings/repos";

impl ReposState {
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read(ADDRESS.into()));
    }

    pub fn reread(&mut self, prw: &dyn Prw) {
        self.feed.reread(|| prw.tool_read(ADDRESS.into()));
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        if self.feed.answer.is_some() || self.feed.is_busy() {
            self.reread(prw);
        }
    }

    pub fn send(&mut self, key: &str, mut body: Value, prw: &dyn Prw) {
        if let Some(shown) = self
            .feed
            .answer
            .as_ref()
            .filter(|shown| !shown.stamp.is_empty())
        {
            body["stamp"] = json!(shown.stamp);
        }
        self.presses
            .send(key, || prw.tool_post(ADDRESS.into(), body));
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.feed.poll(|| prw.tool_read(ADDRESS.into()));
        for (key, told) in self.presses.poll() {
            self.pressed(&key, &told);
        }
    }

    fn pressed(&mut self, key: &str, told: &Told) {
        if let Ok(view) = told.read::<ReposAnswer>("view") {
            self.feed.answer = Some(Arc::new(view));
        }
        if let Ok(editor) = told.read::<PresetEditor>("editor") {
            self.preset = Some(editor);
        }
        if key.starts_with("preset") {
            self.preset_errors = Self::errors_of(told);
        }
        if !told.ok {
            return;
        }
        self.changed |= key != "preset open";
        let kept = |prefix: &str| key.starts_with(prefix);
        if kept("repo ") {
            self.stopping = None;
            let name = key.trim_start_matches("repo ");
            self.drafts
                .retain(|draft, _| !draft.starts_with(&format!("repo {name} ")));
        } else if key == "rule new" {
            self.new_rule = None;
            self.sent_rule = None;
        } else if kept("rule ") {
            self.drafts.retain(|draft, _| !draft.starts_with(key));
        } else if kept("group") {
            self.group = None;
            self.dropping = None;
        } else if key == "preset save" {
            self.preset = None;
        } else if key == "preset delete" {
            self.deleting = None;
        } else if key == "refs" {
            self.drafts.remove("refs");
        }
    }

    fn errors_of(told: &Told) -> BTreeMap<String, String> {
        told.body["errors"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(key, why)| Some((key.clone(), why.as_str()?.to_string())))
            .collect()
    }
}
