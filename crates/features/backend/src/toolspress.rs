use std::collections::HashMap;

use prw_core::open::Target;
use prw_install::extras::{Extra, State as Extras};
use prw_install::howto::HowTo;
use prw_settings::permissions::Permissions;
use prw_settings::repostool::ReposTool;
use prw_settings::undo::Undo;
use prw_settings::undoview::UndoView;
use prw_tickets::Instructions;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;

pub struct ToolRoutes;

impl ToolRoutes {
    pub fn repos(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (
            200,
            ReposTool::of(state_dir, parts.git(), parts.host_or())
                .with_board(Some(parts.board()))
                .answer(),
        )
    }

    pub fn repos_press(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        request: &Value,
    ) -> (u16, Value) {
        ReposTool::of(state_dir, parts.git(), parts.host_or())
            .with_board(Some(parts.board()))
            .press(request)
    }

    fn claude_view(state_dir: &StateDir) -> Value {
        json!({
            "switches": Extras::listed(state_dir),
            "rules": Permissions::rules(),
            "instructions": Instructions { state_dir }.listed(),
        })
    }

    pub fn claude(state_dir: &StateDir) -> (u16, Value) {
        (200, Self::claude_view(state_dir))
    }

    pub fn switch(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        let which = request["which"].as_str().unwrap_or_default();
        let Some(extra) = Extra::parse(which) else {
            return (400, json!({"ok": false, "message": "Which switch?"}));
        };
        let on = request["on"] == json!(true);
        let (ok, message) = match extra.set(state_dir, on) {
            Ok(lines) => (true, lines.join(" · ")),
            Err(why) => (false, why.to_string()),
        };
        (
            if ok { 200 } else { 400 },
            json!({"ok": ok, "message": message, "view": Self::claude_view(state_dir)}),
        )
    }

    pub fn how(state_dir: &StateDir, ask: &HashMap<String, String>) -> (u16, Value) {
        let name = ask.get("name").cloned().unwrap_or_default();
        match HowTo::new(state_dir, &name).sections() {
            Some(found) => (200, found.view(&name)),
            None => (
                404,
                json!({"ok": false, "message": "No text found for that skill."}),
            ),
        }
    }

    pub fn reveal(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        let text = |key: &str| request[key].as_str().unwrap_or_default().to_string();
        let (name, file) = (text("name"), text("file"));
        let done = HowTo::new(state_dir, &name)
            .file_for(&file)
            .map_err(|why| why.to_string())
            .and_then(|path| Target(&path).reveal().map_err(|why| why.to_string()));
        match done {
            Ok(()) => (
                200,
                json!({"ok": true, "message": format!("{file} shown.")}),
            ),
            Err(why) => (400, json!({"ok": false, "message": why})),
        }
    }

    pub fn rules(state_dir: &StateDir) -> (u16, Value) {
        let done = Permissions::add(state_dir);
        let ok = done["ok"] == json!(true);
        (
            if ok { 200 } else { 500 },
            json!({"ok": ok, "message": Permissions::said(&done)}),
        )
    }

    pub fn undo(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (
            200,
            UndoView::view(&Undo::of(state_dir).preview(parts.git())),
        )
    }
}
