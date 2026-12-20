use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub host: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub folder: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rebase_check: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub environments: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub logins: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub default: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub v: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub l: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
}

impl AsRef<str> for Choice {
    fn as_ref(&self) -> &str {
        &self.l
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleSwitch {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub choices: Vec<Choice>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub n: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub who: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub level: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub levels: Vec<Choice>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub switches: Vec<RuleSwitch>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub found: Vec<Found>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub error: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hidden: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub up: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub down: bool,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl RuleRow {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleGroup {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<RuleRow>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedSwitch {
    #[serde(deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedLine {
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub verb: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub level: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub source: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub switches: Vec<FixedSwitch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fixed {
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<FixedLine>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub everyone: FixedLine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blank {
    #[serde(deserialize_with = "NullDefault::read")]
    pub levels: Vec<Choice>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub switches: Vec<RuleSwitch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    #[serde(deserialize_with = "NullDefault::read")]
    pub groups: Vec<RuleGroup>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fixed: Fixed,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub authors: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub blank: Blank,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cell {
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(rename = "where", deserialize_with = "NullDefault::read")]
    pub place: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub decided: String,
    pub over: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Column {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub members: Vec<String>,
    pub count: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LegendKey {
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub word: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grid {
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub columns: Vec<Column>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cells: Vec<Vec<Cell>>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub legend: Vec<LegendKey>,
    pub note: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetItem {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub facts: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Presets {
    #[serde(deserialize_with = "NullDefault::read")]
    pub items: Vec<PresetItem>,
    pub broken: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RefRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub path: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub line: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub bad: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Refs {
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<RefRow>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReposAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub stamp: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub host: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub review_off: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<RepoRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub groups: Vec<Group>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rules: Rules,
    #[serde(deserialize_with = "NullDefault::read")]
    pub grid: Grid,
    #[serde(deserialize_with = "NullDefault::read")]
    pub presets: Presets,
    #[serde(deserialize_with = "NullDefault::read")]
    pub refs: Refs,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetEditor {
    #[serde(deserialize_with = "NullDefault::read")]
    pub heading: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub was: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub base: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub carry: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub host: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub jira_team: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hours_from: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub hours_to: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub check_interval: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MoveDir {
    Up,
    Down,
}

impl MoveDir {
    pub fn word(self) -> &'static str {
        match self {
            MoveDir::Up => "up",
            MoveDir::Down => "down",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do")]
pub enum ReposAct {
    #[serde(rename = "repo.set")]
    RepoSet {
        repo: String,
        key: String,
        value: String,
    },
    #[serde(rename = "repo.stop")]
    RepoStop { repo: String },
    #[serde(rename = "rule.save")]
    RuleSave {
        #[serde(skip_serializing_if = "Option::is_none")]
        n: Option<usize>,
        repo: String,
        who: String,
        level: String,
        auto_approve: String,
        suggest_conflicts: String,
        investigate_checks: String,
    },
    #[serde(rename = "rule.drop")]
    RuleDrop { n: usize },
    #[serde(rename = "rule.move")]
    RuleMove { n: usize, dir: MoveDir },
    #[serde(rename = "group.save")]
    GroupSave {
        was: String,
        name: String,
        logins: Vec<String>,
        repos: Vec<String>,
        default: bool,
    },
    #[serde(rename = "group.drop")]
    GroupDrop { name: String },
    #[serde(rename = "preset.open")]
    PresetOpen { how: String, title: String },
    #[serde(rename = "preset.save")]
    PresetSave { editor: PresetEditor },
    #[serde(rename = "preset.use")]
    PresetUse { title: String },
    #[serde(rename = "preset.delete")]
    PresetDelete { title: String },
    #[serde(rename = "refs.add")]
    RefsAdd { folder: String },
    #[serde(rename = "refs.drop")]
    RefsDrop { folder: String },
    #[serde(rename = "refs.fetch")]
    RefsFetch,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReposPress {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<String>,
    #[serde(flatten)]
    pub act: ReposAct,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReposPressOutcome {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(skip)]
    pub status: u16,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub errors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub editor: Option<PresetEditor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<ReposAnswer>,
}
