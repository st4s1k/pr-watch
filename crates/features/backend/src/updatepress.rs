use std::sync::Arc;

use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const TURN: f64 = 60.0;

pub struct UpdatePress;

impl UpdatePress {
    pub fn check(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let answer = prw_updates::Updates::of(
            state_dir,
            parts.git(),
            parts.feed(),
            parts.programs(),
            parts.notifier(),
        )
        .look_now();
        let code = if answer["ok"] == true { 200 } else { 500 };
        (code, answer)
    }

    pub fn line(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        (
            200,
            prw_updates::Line(
                &prw_updates::Updates::of(
                    state_dir,
                    parts.git(),
                    parts.feed(),
                    parts.programs(),
                    parts.notifier(),
                )
                .status(),
            )
            .answer(),
        )
    }

    pub fn apply(state_dir: &StateDir, parts: &dyn BackendParts, request: &Value) -> (u16, Value) {
        let edition = request["edition"]
            .as_str()
            .and_then(prw_updates::Edition::parse);
        let mut answer = prw_updates::Updates::of(
            state_dir,
            parts.git(),
            parts.feed(),
            parts.programs(),
            parts.notifier(),
        )
        .apply_for(prw_updates::How::Update, edition);
        let restarting = answer["updated"] == true
            && (answer["installedApp"].is_string() || prw_updates::Updates::swapped_app());
        answer["restarting"] = json!(restarting);
        let code = if answer["ok"] == true { 200 } else { 409 };
        (code, answer)
    }

    pub fn install_plus(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let mut answer = prw_updates::Updates::of(
            state_dir,
            parts.git(),
            parts.feed(),
            parts.programs(),
            parts.notifier(),
        )
        .install_plus(prw_updates::How::Update);
        let restarting = answer["updated"] == true && answer["installedApp"].is_string();
        answer["restarting"] = json!(restarting);
        let code = if answer["ok"] == true { 200 } else { 409 };
        (code, answer)
    }

    pub fn whatsnew_typed(
        parts: &dyn BackendParts,
        ask: &prw_answers::whatsnew::WhatsNewAsk,
    ) -> prw_answers::whatsnew::WhatsNew {
        prw_updates::Updates::whats_new_typed(ask, parts.git())
    }

    pub async fn follow(runtime: Arc<AppRuntime>, stop: CancellationToken) {
        loop {
            let (dir, parts) = (runtime.state_dir.clone(), Arc::clone(&runtime.parts));
            let tick = tokio::task::spawn_blocking(move || {
                prw_updates::Updates::of(
                    &dir,
                    parts.git(),
                    parts.feed(),
                    parts.programs(),
                    parts.notifier(),
                )
                .tick()
            });
            tokio::select! {
                () = stop.cancelled() => return,
                _ = tick => {}
            }
            tokio::select! {
                () = tokio::time::sleep(prw_types::clock::real(TURN)) => {}
                () = stop.cancelled() => return,
            }
        }
    }
}
