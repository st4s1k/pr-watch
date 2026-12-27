use std::collections::BTreeMap;

use prw_answers::repostool::{
    Grid, Group, MoveDir, PresetEditor, PresetItem, Presets, RefRow, Refs, RepoRow, ReposAct,
    ReposAnswer, ReposPress, ReposPressOutcome, Rules,
};
use prw_core::config::Settings;
use prw_core::log;
use prw_core::ticketboard::signedout::SignedOut;
use prw_types::clock;
use serde_json::{json, Value};

use crate::file::ConfigFile;
use crate::presetform::{facts, request as preset_request, Editing};
use crate::presets::Presets as StoredPresets;
use crate::refcommits::RefCommits;
use crate::refs::{self, RefRepos};
use crate::repos;
use crate::repostool::{Done, ReposTool, RuleSave, CHANGED_OUTSIDE};
use crate::rules;
use crate::rulesview;

pub struct ReposToolTyped<'a>(pub &'a ReposTool<'a>);

impl ReposToolTyped<'_> {
    pub fn answer_typed(&self) -> Result<ReposAnswer, crate::Error> {
        let tool = self.0;
        let (stamp, raw) = ConfigFile::of(tool.state_dir).read_or_empty_stamped();
        let rows = rules::listed(&raw);
        let view = rulesview::build(&raw, &rows, &serde_json::Map::new());
        let host = Settings::of(tool.state_dir).github_host();
        let repos = repos::listed(&raw)
            .into_iter()
            .map(|row| {
                let name = row.short();
                RepoRow {
                    repo: row.repo,
                    on: row.review,
                    name,
                    host: row.host,
                    folder: row.folder,
                    rebase_check: row.rebase_check,
                    environments: row.environments,
                }
            })
            .collect();
        let rules: Rules =
            serde_json::from_value(ReposTool::rules(view.rules, &rows)).map_err(|why| {
                crate::Error::Json {
                    step: "settings repos rules",
                    why,
                }
            })?;
        let grid: Grid = serde_json::from_value(ReposTool::grid(view.grid)).map_err(|why| {
            crate::Error::Json {
                step: "settings repos grid",
                why,
            }
        })?;
        Ok(ReposAnswer {
            stamp,
            review_off: raw["auto_review"]["on"].as_bool() == Some(false),
            repos,
            groups: Self::groups(&raw),
            rules,
            grid,
            presets: self.presets(&host),
            host,
            refs: self.refs(""),
            extra: BTreeMap::new(),
        })
    }

    fn groups(raw: &Value) -> Vec<Group> {
        raw["groups"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, logins)| {
                let logins = logins
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|one| one.as_str().map(str::to_string))
                    .collect();
                let repos = raw["repos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|entry| entry["reviewer_group"].as_str() == Some(name))
                    .filter_map(|entry| entry["repo"].as_str().map(str::to_string))
                    .collect();
                Group {
                    name: name.clone(),
                    logins,
                    repos,
                    default: raw["default_reviewer_group"].as_str() == Some(name),
                }
            })
            .collect()
    }

    fn presets(&self, host: &str) -> Presets {
        let listed = StoredPresets::of(self.0.state_dir).answer();
        let items = listed["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|preset| PresetItem {
                title: preset["title"].as_str().unwrap_or_default().to_string(),
                facts: facts(preset, host),
            })
            .collect();
        let broken = listed["error"]
            .as_str()
            .map(|why| format!("Your presets are not shown: {why}"));
        Presets { items, broken }
    }

    fn refs(&self, said: &str) -> Refs {
        let now = clock::now();
        let rows = RefRepos::of(self.0.state_dir)
            .status()
            .iter()
            .map(|record| RefRow {
                name: record["name"].as_str().unwrap_or_default().to_string(),
                path: record["path"].as_str().unwrap_or_default().to_string(),
                line: refs::line(record, now),
                bad: !record["error"].is_null(),
            })
            .collect();
        let mut extra = BTreeMap::new();
        extra.insert("said".into(), json!(said));
        Refs { rows, extra }
    }

    fn current_view(&self) -> Option<ReposAnswer> {
        match self.answer_typed() {
            Ok(view) => Some(view),
            Err(why) => {
                log::action(&format!("settings repos view failed: {why}"));
                None
            }
        }
    }

    fn outcome(
        &self,
        ok: bool,
        status: u16,
        message: String,
        errors: BTreeMap<String, String>,
        editor: Option<PresetEditor>,
    ) -> ReposPressOutcome {
        ReposPressOutcome {
            ok,
            status,
            message,
            errors,
            editor,
            view: self.current_view(),
        }
    }

    fn finished(&self, done: Done) -> ReposPressOutcome {
        match done {
            Ok(message) => self.outcome(true, 200, message, BTreeMap::new(), None),
            Err((message, errors)) => self.outcome(false, 400, message, errors, None),
        }
    }

    fn editing_to_editor(editing: &Editing) -> PresetEditor {
        PresetEditor {
            heading: editing.heading.clone(),
            was: editing.was.clone(),
            base: editing.base.clone(),
            carry: editing.carry.clone(),
            title: editing.title.clone(),
            host: editing.host.clone(),
            jira_team: editing.jira_team.clone(),
            hours_from: editing.hours_from.clone(),
            hours_to: editing.hours_to.clone(),
            check_interval: editing.check_interval.clone(),
            repos: editing.repos.clone(),
        }
    }

    fn editor_to_editing(editor: &PresetEditor) -> Editing {
        Editing {
            heading: editor.heading.clone(),
            was: editor.was.clone(),
            base: editor.base.clone(),
            carry: editor.carry.clone(),
            title: editor.title.clone(),
            host: editor.host.clone(),
            jira_team: editor.jira_team.clone(),
            hours_from: editor.hours_from.clone(),
            hours_to: editor.hours_to.clone(),
            check_interval: editor.check_interval.clone(),
            repos: editor.repos.clone(),
        }
    }

    pub fn press_typed(&self, press: &ReposPress) -> ReposPressOutcome {
        let tool = self.0;
        let (stamp, raw) = ConfigFile::of(tool.state_dir).read_or_empty_stamped();
        if ReposTool::acts_on_page(&press.act)
            && press.stamp.as_deref().is_some_and(|seen| seen != stamp)
        {
            return self.outcome(false, 409, CHANGED_OUTSIDE.into(), BTreeMap::new(), None);
        }
        let done = match &press.act {
            ReposAct::RepoSet { repo, key, value } => tool.repo_set_typed(&raw, repo, key, value),
            ReposAct::RepoStop { repo } => tool.repo_stop_typed(&raw, repo),
            ReposAct::RuleSave {
                n,
                repo,
                who,
                level,
                auto_approve,
                suggest_conflicts,
                investigate_checks,
            } => tool.rule_save_typed(
                &raw,
                &RuleSave {
                    asked: *n,
                    repo,
                    who,
                    level,
                    auto_approve,
                    suggest_conflicts,
                    investigate_checks,
                },
            ),
            ReposAct::RuleDrop { n } => tool.rule_drop_typed(&raw, Some(*n)),
            ReposAct::RuleMove { n, dir } => {
                tool.rule_move_typed(&raw, Some(*n), matches!(dir, MoveDir::Up))
            }
            ReposAct::GroupSave {
                was,
                name,
                logins,
                repos,
                default,
            } => tool.group_save_typed(
                &raw,
                was,
                name,
                logins,
                Some(repos.as_slice()),
                Some(*default),
            ),
            ReposAct::GroupDrop { name } => tool.group_drop_typed(&raw, name),
            ReposAct::PresetOpen { how, title } => return self.preset_open(how, title),
            ReposAct::PresetSave { editor } => return self.preset_save(editor),
            ReposAct::PresetUse { title } => return self.preset_use(&raw, title),
            ReposAct::PresetDelete { title } => return self.preset_delete(title),
            ReposAct::RefsAdd { folder } => tool.refs_add_typed(&raw, folder),
            ReposAct::RefsDrop { folder } => tool.refs_drop_typed(&raw, folder),
            ReposAct::RefsFetch => return self.refs_fetch(),
        };
        self.finished(done)
    }

    fn refs_fetch(&self) -> ReposPressOutcome {
        let tool = self.0;
        let done = RefCommits::of(tool.state_dir, tool.git)
            .with_board(tool.board.ok_or(SignedOut::NothingSaved))
            .fetch_now();
        let message = done["message"].as_str().unwrap_or_default().to_string();
        let ok = done["ok"] == json!(true);
        self.outcome(
            ok,
            if ok { 200 } else { 500 },
            message,
            BTreeMap::new(),
            None,
        )
    }

    fn preset_open(&self, how: &str, title: &str) -> ReposPressOutcome {
        match StoredPresets::of(self.0.state_dir).open(how, title) {
            Some(editing) => self.outcome(
                true,
                200,
                String::new(),
                BTreeMap::new(),
                Some(Self::editing_to_editor(&editing)),
            ),
            None => self.outcome(false, 404, "No such preset.".into(), BTreeMap::new(), None),
        }
    }

    fn preset_save(&self, editor: &PresetEditor) -> ReposPressOutcome {
        let mut editing = Self::editor_to_editing(editor);
        let host = Settings::of(self.0.state_dir).github_host();
        let done = StoredPresets::of(self.0.state_dir).save(&host, &preset_request(&editing));
        let message = done["message"].as_str().unwrap_or_default().to_string();
        if done["ok"] == json!(true) {
            return self.outcome(true, 200, message, BTreeMap::new(), None);
        }
        let conflict = done["conflict"].as_str().unwrap_or_default();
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
        let errors = done["errors"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
            .collect();
        self.outcome(
            false,
            400,
            words,
            errors,
            Some(Self::editing_to_editor(&editing)),
        )
    }

    fn preset_use(&self, raw: &Value, title: &str) -> ReposPressOutcome {
        let presets = StoredPresets::of(self.0.state_dir);
        let preview = presets.preview(&json!({"title": title, "config": raw}));
        if preview["ok"] != json!(true) {
            let message = preview["message"].as_str().unwrap_or_default().to_string();
            return self.outcome(false, 400, message, BTreeMap::new(), None);
        }
        let note = StoredPresets::said(title, &preview["changes"]);
        match self.0.save(raw, &preview["config"], true, &|_| None) {
            Ok(said) => self.outcome(
                true,
                200,
                format!("{note}{}", said.trim_start_matches("Saved.")),
                BTreeMap::new(),
                None,
            ),
            Err((message, errors)) => self.outcome(false, 400, message, errors, None),
        }
    }

    fn preset_delete(&self, title: &str) -> ReposPressOutcome {
        let done = StoredPresets::of(self.0.state_dir).delete(&json!({"title": title}));
        let ok = done["ok"] == json!(true);
        let message = done["message"].as_str().unwrap_or_default().to_string();
        self.outcome(
            ok,
            if ok { 200 } else { 400 },
            message,
            BTreeMap::new(),
            None,
        )
    }
}
