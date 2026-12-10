use prw_action::action::Button;
use serde_json::{json, Value};

use crate::cardbuttons::CardButtons;
use crate::cards::CardRoutes;
use crate::runtime::AppRuntime;

pub struct ReviewPress;

impl ReviewPress {
    pub fn button_sync(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let (ok, answer) = Self::pressed_by(runtime, request);
        Self::answer(runtime, ok, answer)
    }

    fn broken(message: &str) -> (bool, Value) {
        (false, json!({"ok": false, "message": message}))
    }

    fn pressed_by(runtime: &AppRuntime, request: &Value) -> (bool, Value) {
        match Button::parse(request) {
            Some(Button::Review(_)) => CardButtons::held(runtime, request)
                .ok()
                .flatten()
                .unwrap_or_else(|| Self::broken("not a press of the review queue")),
            _ => Self::broken("not a press of the review queue"),
        }
    }

    fn answer(runtime: &AppRuntime, ok: bool, mut body: Value) -> (u16, Value) {
        let asks = body["ask"].is_object();
        let code = if ok || asks { 200 } else { 400 };
        CardRoutes::put_state(runtime, &mut body);
        (code, body)
    }
}
