use prw_action::action::SettingsButton;
use prw_answers::actions::SwitchPress;
use prw_answers::refusal::Refusal;
use prw_settings::actions;
use prw_settings::apply::Apply;
use prw_settings::file::ConfigFile;
use prw_settings::presets::Presets;
use prw_settings::refs::RefRepos;
use prw_settings::repostool::CHANGED_OUTSIDE;
use prw_settings::undo::Undo;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

pub struct SettingsPress;

impl SettingsPress {
    fn ok_or(body: Value, other: u16) -> (u16, Value) {
        (
            if body["ok"] == json!(true) {
                200
            } else {
                other
            },
            body,
        )
    }

    pub fn config(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (200, ConfigFile::of(state_dir).answer(parts.git()))
    }

    pub fn save(state_dir: &StateDir, parts: &dyn BackendParts, request: &Value) -> (u16, Value) {
        let now = ConfigFile::of(state_dir).stamp();
        if request["stamp"].as_str().is_some_and(|seen| seen != now) {
            return (
                409,
                json!({"ok": false, "message": CHANGED_OUTSIDE, "errors": {}, "stamp": now}),
            );
        }
        let form = if request["config"].is_object() {
            request["config"].clone()
        } else {
            json!({})
        };
        let check = request["check"] == json!(true);
        let result = Apply::of(state_dir).apply(&form, check, None, parts.git(), parts.host_or());
        Self::ok_or(result, 400)
    }

    pub fn undo_preview(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (200, Undo::of(state_dir).preview(parts.git()))
    }

    pub fn rollback(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        request: &Value,
    ) -> (u16, Value) {
        let result = Undo::of(state_dir).rollback(request, parts.git(), parts.host_or());
        Self::ok_or(result, 400)
    }

    pub fn presets_list(state_dir: &StateDir) -> (u16, Value) {
        (200, Presets::of(state_dir).answer())
    }

    pub fn refs_list(state_dir: &StateDir) -> (u16, Value) {
        (200, json!({"repos": RefRepos::of(state_dir).status()}))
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
