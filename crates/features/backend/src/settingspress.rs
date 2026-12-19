use prw_action::action::SettingsButton;
use prw_settings::actions;
use prw_settings::apply::Apply;
use prw_settings::file::ConfigFile;
use prw_settings::presets::Presets;
use prw_settings::refs::RefRepos;
use prw_settings::repostool::CHANGED_OUTSIDE;
use prw_settings::undo::Undo;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cards::CardRoutes;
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

    fn signed<'a>(state_dir: &'a StateDir, request: &Value) -> actions::Press<'a> {
        let place = if request["panel"] == json!(true) {
            "panel"
        } else {
            "dashboard"
        };
        actions::Press {
            state_dir,
            by: format!("{place}: {}", Self::word(request)),
        }
    }

    fn word(request: &Value) -> &str {
        request["action"].as_str().unwrap_or_default()
    }

    fn said(runtime: &AppRuntime, ok: bool, message: &str) -> (u16, Value) {
        let mut answer = json!({"ok": ok, "message": message});
        CardRoutes::put_state(runtime, &mut answer);
        (if ok { 200 } else { 400 }, answer)
    }

    pub fn button(
        runtime: &AppRuntime,
        button: SettingsButton<'_>,
        request: &Value,
    ) -> (u16, Value) {
        let (ok, message) = Self::signed(&runtime.state_dir, request).button(button);
        Self::said(runtime, ok, &message)
    }

    pub fn switch(runtime: &AppRuntime, request: &Value) -> Option<(u16, Value)> {
        let repo = request["repo"].as_str().unwrap_or_default();
        let (ok, message) =
            Self::signed(&runtime.state_dir, request).switch(Self::word(request), repo)?;
        Some(Self::said(runtime, ok, &message))
    }
}
