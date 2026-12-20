use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses};
use crate::toolparts::ToolEdits;
pub use prw_answers::repostool::{
    Blank, Cell, Choice, Column, Fixed, FixedLine, FixedSwitch, Found, Grid, Group, LegendKey,
    MoveDir, PresetEditor, PresetItem, Presets, RefRow, Refs, RepoRow, ReposAct, ReposAnswer,
    ReposPress, ReposPressOutcome, RuleGroup, RuleRow, RuleSwitch, Rules,
};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoNames {
    pub key: String,
    pub switch: String,
}

impl RepoNames {
    pub fn of(repo: &str) -> Self {
        RepoNames {
            key: format!("repo {repo}"),
            switch: format!("Auto review {repo}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleNames {
    pub key: String,
    pub repo: String,
    pub who_key: String,
    pub who: String,
    pub pick: String,
    pub level: String,
    pub remove: String,
    pub up: String,
    pub down: String,
    pub switches: Vec<[String; 2]>,
}

impl RuleNames {
    pub fn of(row: &RuleRow) -> Self {
        let n = row.n;
        let shown = n + 1;
        RuleNames {
            key: format!("rule {n}"),
            repo: format!("Repo of rule {shown}"),
            who_key: format!("rule {n} who"),
            who: format!("Author of rule {shown}: a login or a group; empty for anyone"),
            pick: format!("Pick the author of rule {shown}"),
            level: format!("How PRs of rule {shown} are reviewed"),
            remove: format!("Remove rule {shown}"),
            up: format!("Move rule {shown} up"),
            down: format!("Move rule {shown} down"),
            switches: row
                .switches
                .iter()
                .map(|switch| {
                    let label = &switch.label;
                    [format!("· {label}"), format!("{label} of rule {shown}")]
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReposLabels {
    pub repos: Vec<RepoNames>,
    pub rules: Vec<Vec<RuleNames>>,
}

impl ReposLabels {
    pub fn of(answer: &ReposAnswer) -> Self {
        Self {
            repos: answer
                .repos
                .iter()
                .map(|repo| RepoNames::of(&repo.repo))
                .collect(),
            rules: answer
                .rules
                .groups
                .iter()
                .map(|group| group.rows.iter().map(RuleNames::of).collect())
                .collect(),
        }
    }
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

    pub fn act(&self, n: Option<usize>) -> ReposAct {
        ReposAct::RuleSave {
            n,
            repo: self.repo.clone(),
            who: self.who.clone(),
            level: self.level.clone(),
            auto_approve: self.auto_approve.clone(),
            suggest_conflicts: self.suggest_conflicts.clone(),
            investigate_checks: self.investigate_checks.clone(),
        }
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

    pub fn act(&self) -> ReposAct {
        ReposAct::GroupSave {
            was: self.was.clone(),
            name: self.name.clone(),
            logins: self.logins.clone(),
            repos: self.repos.clone(),
            default: self.default,
        }
    }
}

#[derive(Default)]
pub struct ReposState {
    pub feed: Feed<ReposAnswer>,
    pub presses: Presses<ReposPressOutcome>,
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
    labels_for: Option<Arc<ReposAnswer>>,
    labels: Arc<ReposLabels>,
}

impl ReposState {
    pub fn labels(&mut self, answer: &Arc<ReposAnswer>) -> Arc<ReposLabels> {
        if self
            .labels_for
            .as_ref()
            .is_some_and(|cached| Arc::ptr_eq(cached, answer))
        {
            return Arc::clone(&self.labels);
        }
        let built = Arc::new(ReposLabels::of(answer));
        self.labels_for = Some(Arc::clone(answer));
        self.labels = Arc::clone(&built);
        built
    }

    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.repos_tool());
    }

    pub fn reread(&mut self, prw: &dyn Prw) {
        self.feed.reread(|| prw.repos_tool());
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        if self.feed.answer.is_some() || self.feed.is_busy() {
            self.reread(prw);
        }
    }

    pub fn send(&mut self, key: &str, act: ReposAct, prw: &dyn Prw) {
        let press = ReposPress {
            stamp: self
                .feed
                .answer
                .as_ref()
                .filter(|shown| !shown.stamp.is_empty())
                .map(|shown| shown.stamp.clone()),
            act,
        };
        self.presses.send(key, || prw.repos_tool_press(press));
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.feed.poll(|| prw.repos_tool());
        for (key, result) in self
            .presses
            .poll_checked_with(|o| (o.ok, o.message.clone()))
        {
            if let Ok(outcome) = result {
                self.pressed(&key, &outcome);
            }
        }
    }

    fn pressed(&mut self, key: &str, outcome: &ReposPressOutcome) {
        if let Some(view) = &outcome.view {
            self.feed.answer = Some(Arc::new(view.clone()));
        }
        if let Some(editor) = &outcome.editor {
            self.preset = Some(editor.clone());
        }
        if key.starts_with("preset") {
            self.preset_errors.clone_from(&outcome.errors);
        }
        if !outcome.ok {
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
        } else if kept("rule group ") {
            self.drafts.retain(|draft, _| !draft.starts_with("rule "));
        } else if kept("rule ") {
            let own = format!("{key} ");
            self.drafts
                .retain(|draft, _| draft != key && !draft.starts_with(&own));
        } else if kept("group") {
            if self
                .group
                .as_ref()
                .is_some_and(|editor| key == format!("group {}", editor.was))
            {
                self.group = None;
            }
            if self
                .dropping
                .as_ref()
                .is_some_and(|name| key == format!("group {name}"))
            {
                self.dropping = None;
            }
        } else if key == "preset save" {
            self.preset = None;
        } else if key == "preset delete" {
            self.deleting = None;
        } else if key == "refs" {
            self.drafts.remove("refs");
        }
    }
}
