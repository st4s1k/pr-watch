use crate::openeditor::{Editor, OpenEditor};
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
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

impl Editor for GroupEditor {
    const KIND: &'static str = "group";

    fn was(&self) -> &str {
        &self.was
    }
}

impl Editor for PresetEditor {
    const KIND: &'static str = "preset";

    fn was(&self) -> &str {
        &self.was
    }
}

pub enum PresetWanted {
    Read { how: String, title: String },
    Answered(Box<PresetEditor>),
}

struct SentText {
    draft: String,
    value: String,
    typed: bool,
}

impl SentText {
    fn of(act: &ReposAct, drafts: &BTreeMap<String, String>) -> Option<Self> {
        let (draft, value) = match act {
            ReposAct::RepoSet { repo, key, value } => (format!("repo {repo} {key}"), value),
            ReposAct::RuleSave {
                n: Some(n), who, ..
            } => (format!("rule {n} who"), who),
            ReposAct::RuleSave { n: None, .. }
            | ReposAct::RepoStop { .. }
            | ReposAct::RuleDrop { .. }
            | ReposAct::RuleMove { .. }
            | ReposAct::GroupSave { .. }
            | ReposAct::GroupDrop { .. }
            | ReposAct::PresetOpen { .. }
            | ReposAct::PresetSave { .. }
            | ReposAct::PresetUse { .. }
            | ReposAct::PresetDelete { .. }
            | ReposAct::RefsAdd { .. }
            | ReposAct::RefsDrop { .. }
            | ReposAct::RefsFetch => return None,
        };
        Some(SentText {
            typed: drafts.contains_key(&draft),
            value: value.clone(),
            draft,
        })
    }

    fn clear_from(&self, drafts: &mut BTreeMap<String, String>) {
        if drafts.get(&self.draft) == Some(&self.value) {
            drafts.remove(&self.draft);
        }
    }

    fn is_taken_back(&self, drafts: &BTreeMap<String, String>) -> bool {
        self.typed && !drafts.contains_key(&self.draft)
    }
}

struct SavedRule {
    n: usize,
    repo: String,
    who: String,
    level: String,
}

impl SavedRule {
    fn of(act: &ReposAct) -> Option<Self> {
        let ReposAct::RuleSave {
            n: Some(n),
            repo,
            who,
            level,
            ..
        } = act
        else {
            return None;
        };
        Some(SavedRule {
            n: *n,
            repo: repo.clone(),
            who: who.trim_start_matches('@').to_string(),
            level: level.clone(),
        })
    }

    fn is_shown_by(&self, row: &RuleRow) -> bool {
        self.n == row.n && self.repo == row.repo && self.who == row.who && self.level == row.level
    }
}

struct RulePlaces<'a> {
    was: &'a ReposAnswer,
    now: &'a ReposAnswer,
    own: Option<usize>,
    flying: Vec<&'a SavedRule>,
}

impl RulePlaces<'_> {
    fn hold_another_rule(&self) -> bool {
        let stays = |was: &RuleRow| {
            Self::rows(self.now)
                .find(|now| now.n == was.n)
                .is_some_and(|now| {
                    Self::is_same_rule(was, now)
                        || self.flying.iter().any(|save| save.is_shown_by(now))
                })
        };
        Self::rows(self.was).any(|was| Some(was.n) != self.own && !stays(was))
    }

    fn rows(answer: &ReposAnswer) -> impl Iterator<Item = &RuleRow> {
        answer.rules.groups.iter().flat_map(|group| &group.rows)
    }

    fn is_same_rule(was: &RuleRow, now: &RuleRow) -> bool {
        let mut used = was.switches.iter().filter(|switch| was.uses(&switch.key));
        was.repo == now.repo
            && was.who == now.who
            && was.level == now.level
            && used.all(|switch| was.switch(&switch.key) == now.switch(&switch.key))
    }
}

struct SentPress {
    text: Option<SentText>,
    rule: Option<SavedRule>,
    preset_was: Option<String>,
    shown: Option<Arc<ReposAnswer>>,
}

struct WaitingField {
    key: String,
    act: ReposAct,
    text: SentText,
}

struct Refusal {
    text: SentText,
    said: Said,
}

#[derive(Default)]
pub struct ReposState {
    pub feed: Feed<ReposAnswer>,
    pub presses: Presses<ReposPressOutcome>,
    pub drafts: BTreeMap<String, String>,
    pub edits: ToolEdits,
    pub new_rule: Option<RuleDraft>,
    pub sent_rule: Option<RuleDraft>,
    pub new_author_before: Option<String>,
    pub stopping: Option<String>,
    pub dropping: Option<String>,
    pub group: OpenEditor<GroupEditor, GroupEditor>,
    pub preset: OpenEditor<PresetEditor, PresetWanted>,
    pub deleting: Option<String>,
    pub preset_errors: BTreeMap<String, String>,
    pub changed: bool,
    sent: BTreeMap<String, SentPress>,
    waiting: BTreeMap<String, WaitingField>,
    refusals: BTreeMap<String, Refusal>,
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
        if self.press(key, act, prw) {
            self.refusals.remove(key);
        }
    }

    fn press(&mut self, key: &str, act: ReposAct, prw: &dyn Prw) -> bool {
        let text = SentText::of(&act, &self.drafts);
        let press = ReposPress {
            stamp: self
                .feed
                .answer
                .as_ref()
                .filter(|shown| !shown.stamp.is_empty())
                .map(|shown| shown.stamp.clone()),
            act: act.clone(),
        };
        let went = self.presses.send(key, || prw.repos_tool_press(press));
        if went {
            let rule = SavedRule::of(&act);
            let preset_was = if let ReposAct::PresetSave { editor } = &act {
                Some(editor.was.clone())
            } else {
                None
            };
            let shown = self.feed.answer.clone();
            self.sent.insert(
                key.to_string(),
                SentPress {
                    text,
                    rule,
                    preset_was,
                    shown,
                },
            );
        } else if let (Some(text), ReposAct::RepoSet { .. }) = (text, &act) {
            let key = key.to_string();
            self.waiting
                .insert(text.draft.clone(), WaitingField { key, act, text });
        }
        went
    }

    fn send_waiting(&mut self, prw: &dyn Prw) {
        for field in std::mem::take(&mut self.waiting).into_values() {
            if !field.text.is_taken_back(&self.drafts) {
                self.press(&field.key, field.act, prw);
            }
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        let was = self.feed.answer.clone();
        if self.feed.poll(|| prw.repos_tool()) {
            self.clear_moved_rule_drafts(was.as_deref(), None);
        }
        for (key, result) in self
            .presses
            .poll_checked_with(|o| (o.ok, o.message.clone()))
        {
            let Some(sent) = self.sent.remove(&key) else {
                continue;
            };
            if let Ok(outcome) = result {
                self.pressed(&key, &sent, &outcome);
            }
            self.keep_refusal(&key, sent.text);
        }
        self.send_waiting(prw);
    }

    fn keep_refusal(&mut self, key: &str, text: Option<SentText>) {
        let kept = self.refusals.remove(key);
        if let Some(said) = self.presses.said(key).filter(|said| !said.ok).cloned() {
            if let Some(text) = text {
                self.refusals
                    .insert(key.to_string(), Refusal { text, said });
            }
            return;
        }
        let Some(refusal) = kept else {
            return;
        };
        let saved_since = text.is_some_and(|text| text.draft == refusal.text.draft);
        if !saved_since && !refusal.text.is_taken_back(&self.drafts) {
            self.presses.say(key, refusal.said.clone());
            self.refusals.insert(key.to_string(), refusal);
        }
    }

    fn pressed(&mut self, key: &str, sent: &SentPress, outcome: &ReposPressOutcome) {
        if let Some(view) = &outcome.view {
            let replaced = self.feed.answer.replace(Arc::new(view.clone()));
            let (was, own) = if outcome.ok && key.starts_with("rule ") {
                (&sent.shown, sent.rule.as_ref().map(|rule| rule.n))
            } else {
                (&replaced, None)
            };
            self.clear_moved_rule_drafts(was.as_deref(), own);
        }
        if key == "preset open" {
            self.preset_read(outcome.editor.as_ref());
        } else if key == "preset save" {
            self.preset_saved(sent.preset_was.as_deref(), outcome);
        }
        if !outcome.ok {
            return;
        }
        self.changed |= key != "preset open";
        let kept = |prefix: &str| key.starts_with(prefix);
        if kept("repo ") {
            self.stopping = None;
            if let Some(text) = &sent.text {
                text.clear_from(&mut self.drafts);
            } else {
                let own = format!("{key} ");
                self.drafts.retain(|draft, _| !draft.starts_with(&own));
                self.waiting.retain(|draft, _| !draft.starts_with(&own));
            }
        } else if key == "rule new" {
            self.new_rule = None;
            self.sent_rule = None;
        } else if kept("rule group ") {
            match &sent.text {
                Some(text) => text.clear_from(&mut self.drafts),
                None => self.clear_rule_drafts(),
            }
        } else if kept("rule ") {
            let own = format!("{key} ");
            self.drafts
                .retain(|draft, _| draft != key && !draft.starts_with(&own));
        } else if kept("group") {
            if self
                .group
                .now()
                .is_some_and(|editor| key == format!("group {}", editor.was))
            {
                self.group.close();
            }
            if self
                .dropping
                .as_ref()
                .is_some_and(|name| key == format!("group {name}"))
            {
                self.dropping = None;
            }
        } else if key == "preset delete" {
            self.deleting = None;
        } else if key == "refs" {
            self.drafts.remove("refs");
        }
    }

    pub fn open_group(&mut self, wanted: GroupEditor) {
        if let Some(editor) = self.group.free_for(wanted) {
            self.group.open(editor);
        }
    }

    pub fn open_preset(&mut self, wanted: PresetWanted) -> Option<ReposAct> {
        match self.preset.free_for(wanted)? {
            PresetWanted::Read { how, title } => Some(ReposAct::PresetOpen { how, title }),
            PresetWanted::Answered(editor) => {
                self.preset.open(*editor);
                self.preset_errors.clear();
                None
            }
        }
    }

    fn preset_read(&mut self, editor: Option<&PresetEditor>) {
        let Some(editor) = editor else {
            return;
        };
        if !self.preset.is_asking() {
            self.open_preset(PresetWanted::Answered(Box::new(editor.clone())));
        }
    }

    fn preset_saved(&mut self, was: Option<&str>, outcome: &ReposPressOutcome) {
        let Some(open) = self
            .preset
            .now_mut()
            .filter(|open| Some(open.was.as_str()) == was)
        else {
            return;
        };
        if outcome.ok {
            self.preset.close();
            return;
        }
        self.preset_errors.clone_from(&outcome.errors);
        if let Some(refused) = &outcome.editor {
            open.was.clone_from(&refused.was);
            open.base.clone_from(&refused.base);
        }
    }

    fn clear_moved_rule_drafts(&mut self, was: Option<&ReposAnswer>, own: Option<usize>) {
        let (Some(was), Some(now)) = (was, self.feed.answer.as_deref()) else {
            return;
        };
        let flying = self.sent.values().filter_map(|sent| sent.rule.as_ref());
        let places = RulePlaces {
            was,
            now,
            own,
            flying: flying.collect(),
        };
        if places.hold_another_rule() {
            self.clear_rule_drafts();
        }
    }

    fn clear_rule_drafts(&mut self) {
        self.edits.give_up("rule ");
        self.drafts.retain(|draft, _| !draft.starts_with("rule "));
    }
}
