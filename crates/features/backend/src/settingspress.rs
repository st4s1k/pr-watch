use std::collections::BTreeMap;

use prw_action::action::SettingsButton;
use prw_answers::actions::SwitchPress;
use prw_answers::refusal::{Refusal, RefusalKind};
use prw_answers::settings::{
    ConfigAnswer, ConfigSave, ConfigSaveOutcome, PresetsAnswer, RefsAnswer, UndoPreview,
};
use prw_settings::actions;
use prw_settings::apply::Apply;
use prw_settings::file::ConfigFile;
use prw_settings::presets::Presets;
use prw_settings::refs::RefRepos;
use prw_settings::repostool::CHANGED_OUTSIDE;
use prw_settings::undo::Undo;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct SettingsPress;

impl SettingsPress {
    pub fn config_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<ConfigAnswer, Refusal> {
        Refusal::from_json(ConfigFile::of(state_dir).answer(parts.git()))
    }

    pub fn save_typed(
        runtime: &AppRuntime,
        save: &ConfigSave,
    ) -> Result<ConfigSaveOutcome, (RefusalKind, ConfigSaveOutcome)> {
        let now = ConfigFile::of(&runtime.state_dir).stamp();
        if save.stamp.as_deref().is_some_and(|seen| seen != now) {
            return Err((
                RefusalKind::Conflict,
                ConfigSaveOutcome {
                    ok: false,
                    message: Some(CHANGED_OUTSIDE.into()),
                    errors: BTreeMap::new(),
                    stamp: Some(now),
                    extra: BTreeMap::new(),
                },
            ));
        }
        let form = if save.config.is_object() {
            save.config.clone()
        } else {
            json!({})
        };
        let outcome = Apply::of(&runtime.state_dir).apply_typed(
            &form,
            save.check,
            None,
            runtime.parts.git(),
            runtime.parts.host_or(),
        );
        if outcome.ok {
            runtime.nudge();
            Ok(outcome)
        } else {
            Err((RefusalKind::BadInput, outcome))
        }
    }

    pub fn undo_preview_typed(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
    ) -> Result<UndoPreview, Refusal> {
        Refusal::from_json(Undo::of(state_dir).preview(parts.git()))
    }

    pub fn rollback_typed(
        runtime: &AppRuntime,
        mark: Option<&str>,
    ) -> Result<ConfigSaveOutcome, (RefusalKind, ConfigSaveOutcome)> {
        let outcome = Undo::of(&runtime.state_dir).rollback_typed(
            mark,
            runtime.parts.git(),
            runtime.parts.host_or(),
        );
        if outcome.ok {
            runtime.nudge();
            Ok(outcome)
        } else {
            Err((RefusalKind::BadInput, outcome))
        }
    }

    pub fn rollback_message_typed(runtime: &AppRuntime, mark: &str) -> Result<String, Refusal> {
        match Self::rollback_typed(runtime, Some(mark)) {
            Ok(outcome) => Ok(outcome.message.unwrap_or_default()),
            Err((_, outcome)) => Err(Refusal::bad_input(outcome.message.unwrap_or_default())),
        }
    }

    pub fn presets_list_typed(state_dir: &StateDir) -> Result<PresetsAnswer, Refusal> {
        Refusal::from_json(Presets::of(state_dir).answer())
    }

    pub fn refs_list_typed(state_dir: &StateDir) -> Result<RefsAnswer, Refusal> {
        Refusal::from_json(json!({"repos": RefRepos::of(state_dir).status()}))
    }

    fn signed_by<'a>(state_dir: &'a StateDir, from_panel: bool, word: &str) -> actions::Press<'a> {
        let place = if from_panel { "panel" } else { "dashboard" };
        actions::Press {
            state_dir,
            by: format!("{place}: {word}"),
        }
    }

    pub fn button_typed(
        state_dir: &StateDir,
        button: SettingsButton<'_>,
        from_panel: bool,
    ) -> Result<String, Refusal> {
        let word = match button {
            SettingsButton::Interval { .. } => "interval",
            SettingsButton::Hours { .. } => "hours",
            SettingsButton::WhatsNew { .. } => "whats-new",
        };
        match Self::signed_by(state_dir, from_panel, word).button(button) {
            (true, message) => Ok(message),
            (false, message) => Err(Refusal::bad_input(message)),
        }
    }

    pub fn switch_typed(runtime: &AppRuntime, switch: &SwitchPress) -> Result<String, Refusal> {
        let Some(def) = prw_settings::switches::Switch::find(switch.kind.id()) else {
            return Err(Refusal::not_found(
                "This address is not built into this app yet.",
            ));
        };
        match Self::signed_by(&runtime.state_dir, switch.from_panel, &switch.audit_word()).flip(
            def,
            switch.on,
            switch.repo.as_deref(),
        ) {
            Ok(message) => {
                runtime.nudge();
                Ok(message)
            }
            Err(why) => Err(Refusal::bad_input(why.to_string())),
        }
    }
}

#[cfg(test)]
#[path = "tests/settingspress.rs"]
mod tests;
