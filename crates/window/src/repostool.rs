// Settings › Repos & rules as the window keeps it: `GET /api/settings/repos` gives the repos you watch, your groups, the rules by
// kind with what the check finds on each, the effective settings grid, your team presets and the reference repos, all worded by
// `prw`. Each change is one press (`POST /api/settings/repos`, `{do: ...}`) saved at once; the answer carries the view after it,
// and a refusal the rule it breaks. The window keeps what is typed and not yet kept (a draft), what is open (an editor) and what
// asks first (a stop, a delete).
use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::reponames::RepoNames;
use crate::rulenames::RuleNames;
use crate::toolfeed::{Feed, Presses};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// One watched repo: its Auto review switch and its details.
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

/// A named list of GitHub logins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Group {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub logins: Vec<String>,
}

/// One choice of a rule's list: `v` is what is saved, `l` the words, `on` whether it is the one in force.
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

/// One of a rule's three switches (approval, conflicts, checks) with its choices.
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

/// What the check finds on a rule: it never applies, disagrees with another, changes nothing, or wins over one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Found {
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
}

/// One rule: where it applies (a repo, an author), how its PRs are reviewed and its switches.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RuleRow {
    /// Its place in the list, which a press names it by.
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
    /// Whether the rule is Not reviewed, which leaves out its switches.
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

    /// The choice of a switch in force, or "".
    pub fn switch(&self, key: &str) -> &str {
        self.switches
            .iter()
            .find(|switch| switch.key == key)
            .and_then(|switch| switch.choices.iter().find(|choice| choice.on))
            .map_or("", |choice| choice.v.as_str())
    }

    /// Whether the switch applies: Comments only never approves.
    pub fn uses(&self, key: &str) -> bool {
        !self.hidden && !(key == "auto_approve" && self.level == "comments")
    }

    /// The verb of the sentence: "get", "are reviewed" or "are".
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

/// One group of the list (Repo + author, Authors, Each repo): its title, its line and its rules.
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

/// A built-in line of the rules: what a repo's Auto review switch gives, or Everyone's.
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
    /// Everyone's switches: [word, value].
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

/// The choices of a rule not kept yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Blank {
    #[serde(deserialize_with = "null_default")]
    pub levels: Vec<Choice>,
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<RuleSwitch>,
}

/// The rules: by kind, with the built-in lines under them, and what the author's list offers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Rules {
    #[serde(deserialize_with = "null_default")]
    pub groups: Vec<RuleGroup>,
    #[serde(deserialize_with = "null_default")]
    pub fixed: Fixed,
    /// The names of the watched repos, for a rule's repo list.
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<String>,
    /// The groups, then the logins: what a rule's author may be picked from.
    #[serde(deserialize_with = "null_default")]
    pub authors: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub blank: Blank,
}

/// One cell of the effective settings: its words and tone, and the rule that decided it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cell {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    /// `full`, `comments` or `off`.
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

/// The effective settings: what every repo and author gets, repos down and authors across.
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
    /// "approval: auto everywhere" when every cell approves the same way.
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
    /// Why your presets are not shown, when the file does not read.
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

/// `GET /api/settings/repos`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReposAnswer {
    /// The default GitHub host, the hint of a repo's Host.
    #[serde(deserialize_with = "null_default")]
    pub host: String,
    /// Automatic review is off for all repos: a repo's switch does nothing.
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

/// A team preset in its editor: the fields as they are typed, which `prw` reads back (`presetform`).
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

/// A rule not kept yet: what is picked and typed on its row, saved once it says where and what it changes.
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
    /// Sets the switch `key` (`auto_approve`, `suggest_conflicts` or `investigate_checks`) to `value`.
    pub fn set_switch(&mut self, key: &str, value: String) {
        if key == "auto_approve" {
            self.auto_approve = value;
        } else if key == "suggest_conflicts" {
            self.suggest_conflicts = value;
        } else {
            self.investigate_checks = value;
        }
    }

    /// The choice of the switch `key`.
    pub fn switch(&self, key: &str) -> &str {
        if key == "auto_approve" {
            &self.auto_approve
        } else if key == "suggest_conflicts" {
            &self.suggest_conflicts
        } else {
            &self.investigate_checks
        }
    }

    /// The press that keeps the draft as a new rule.
    pub fn press(&self) -> Value {
        json!({"do": "rule.save", "repo": self.repo, "who": self.who, "level": self.level,
            "auto_approve": self.auto_approve, "suggest_conflicts": self.suggest_conflicts,
            "investigate_checks": self.investigate_checks})
    }
}

/// A group in its editor: its name, its logins, and the name it had.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupEditor {
    pub was: String,
    pub name: String,
    pub logins: Vec<String>,
    /// The login being typed.
    pub typing: String,
}

impl GroupEditor {
    /// The press that keeps it.
    pub fn press(&self) -> Value {
        json!({"do": "group.save", "was": self.was, "name": self.name, "logins": self.logins})
    }
}

/// What the window keeps of Repos & rules.
#[derive(Default)]
pub struct ReposState {
    pub feed: Feed<ReposAnswer>,
    pub presses: Presses,
    /// Text typed on a control and not kept yet, by the control's key.
    pub drafts: BTreeMap<String, String>,
    pub new_rule: Option<RuleDraft>,
    /// The draft last sent, so a leave of the same text sends nothing twice.
    pub sent_rule: Option<RuleDraft>,
    /// The repo asked to stop watching, until answered.
    pub stopping: Option<String>,
    /// A group asked to be removed, until answered.
    pub dropping: Option<String>,
    pub group: Option<GroupEditor>,
    pub preset: Option<PresetEditor>,
    /// The preset asked to be deleted, until answered.
    pub deleting: Option<String>,
    /// The errors of the preset's editor, by field (`title`, `host`, `jira_team`, `hours`, `check_interval`, `repos`).
    pub preset_errors: BTreeMap<String, String>,
    /// A press was kept: the plain settings (the reference repos, what a preset sets) are to be read again.
    pub changed: bool,
}

const ADDRESS: &str = "/api/settings/repos";

impl ReposState {
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read(ADDRESS.into()));
    }

    /// Reads again, as after a repo was added.
    pub fn reread(&mut self, prw: &dyn Prw) {
        self.feed.reread(|| prw.tool_read(ADDRESS.into()));
    }

    /// Sends a press under `key` (its control's), which says its words under that control.
    pub fn send(&mut self, key: &str, body: Value, prw: &dyn Prw) {
        self.presses
            .send(key, || prw.tool_post(ADDRESS.into(), body));
    }

    /// Takes the answers that came: the view after each press, whether it was done or refused, and what a press leaves.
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

    /// The errors a refusal names, by key.
    fn errors_of(told: &Told) -> BTreeMap<String, String> {
        told.body["errors"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(key, why)| Some((key.clone(), why.as_str()?.to_string())))
            .collect()
    }
}
