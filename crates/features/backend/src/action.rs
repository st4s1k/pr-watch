use std::sync::Arc;
use std::time::Duration;

use prw_action::action::Button;
use prw_core::log::{self, OrLog};
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cardbuttons::CardButtons;
use crate::cards::CardRoutes;
use crate::logacts::LogActs;
use crate::reviewpress::ReviewPress;
use crate::routes::Backend;
use crate::runtime::AppRuntime;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;

const SLOW: Duration = Duration::from_secs(2);

pub struct Buttons;

impl Buttons {
    fn loop_answer(runtime: &AppRuntime, mut answer: Value) -> (u16, Value) {
        let code = if answer["ok"] == true { 200 } else { 409 };
        CardRoutes::put_state(runtime, &mut answer);
        (code, answer)
    }

    pub async fn action(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        let begun = clock::begin();
        let answer = Self::dispatch(runtime, request).await;
        Self::slow(
            request,
            Duration::from_secs_f64(clock::elapsed(begun)),
            answer.0,
        );
        answer
    }

    fn slow(request: &Value, took: Duration, status: u16) {
        if took < SLOW {
            return;
        }
        let pr = PrKey::pressed(request);
        let on = if pr.number().get() == 0 {
            String::new()
        } else {
            format!(" {}#{}", pr.repo(), pr.number())
        };
        let word = request["action"].as_str().unwrap_or_default();
        log::action(&format!("press {word}{on}: {} s, {status}", took.as_secs()));
    }

    async fn dispatch(runtime: &Arc<AppRuntime>, request: &Value) -> (u16, Value) {
        match Button::parse(request) {
            Some(Button::Loop(button)) => {
                let answer = runtime.watcher.act(button).await;
                let rt = Arc::clone(runtime);
                tokio::task::spawn_blocking(move || Self::loop_answer(&rt, answer))
                    .await
                    .unwrap_or_else(|_| (500, json!({"ok": false, "message": "the press broke"})))
            }
            Some(Button::Quit) => {
                runtime.request_quit();
                (200, json!({"ok": true}))
            }
            Some(Button::TakeWatcher) => {
                Self::retired("the check loop runs in this app: nothing to move")
            }
            Some(Button::PauseNoteSeen) => Self::retired("no pause from before to see"),
            _ => {
                let rt = Arc::clone(runtime);
                let body = request.clone();
                tokio::task::spawn_blocking(move || Self::dispatch_sync(&rt, &body))
                    .await
                    .unwrap_or_else(|_| (500, json!({"ok": false, "message": "the press broke"})))
            }
        }
    }

    fn dispatch_sync(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        match Button::parse(request) {
            Some(button) => match button {
                Button::RevealLog(name) => LogActs::reveal_log(&runtime.state_dir, name),
                Button::RevealLogs => LogActs::reveal_logs(&runtime.state_dir),
                Button::SupportBundle => LogActs::support_bundle(runtime),
                Button::RebaseNow { .. }
                | Button::ConflictSolve(_)
                | Button::CheckRerun { .. }
                | Button::CheckAgain(_)
                | Button::MergeAgain(_)
                | Button::PrStop(_)
                | Button::PrResume(_)
                | Button::PrReviewers { .. }
                | Button::Fix(_) => Self::held(runtime, request),
                Button::ProviderNoteSeen => Self::provider_note_seen(runtime),
                Button::MigrationPlusDismiss => Self::migration_plus_dismiss(runtime),
                Button::EndRogue(id) => SessionRoutes::end_rogue(runtime, id),
                Button::SessionEnd(id) => SessionRoutes::end_session(runtime, id),
                Button::Review(_) => ReviewPress::button_sync(runtime, request),
                Button::Settings(button) => SettingsPress::button(runtime, button, request),
                Button::Loop(_) | Button::Quit | Button::TakeWatcher | Button::PauseNoteSeen => {
                    (500, json!({"ok": false, "message": "the press broke"}))
                }
            },
            None => match SettingsPress::switch(runtime, request) {
                Some(answer) => answer,
                None => Backend::not_yet(),
            },
        }
    }

    fn held(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let parsed = Button::parse(request);
        let fix = matches!(parsed, Some(Button::Fix(_)));
        let conflict = parsed.as_ref().and_then(CardButtons::flight_key);
        match CardButtons::held(runtime, request) {
            Ok(Some((true, body))) => (200, body),
            Ok(Some((false, body))) => {
                let code = if fix
                    || (conflict.is_some()
                        && body["message"]
                            .as_str()
                            .is_some_and(|m| m.ends_with(": already running")))
                {
                    409
                } else {
                    400
                };
                (code, body)
            }
            Ok(None) => Self::retired("not a press that waits"),
            Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
        }
    }

    fn retired(said: &str) -> (u16, Value) {
        (200, json!({"ok": true, "message": said}))
    }

    fn provider_note_seen(runtime: &AppRuntime) -> (u16, Value) {
        let note = json!({"seen": ["claude", "agy"], "dismissed": true}).to_string();
        runtime
            .write_blocking(move |conn| {
                prw_store::keep::Keep::on(conn)
                    .serve_put("providers_seen", &note)
                    .or_log("providers seen");
            })
            .or_log("providers seen");
        (200, json!({"ok": true}))
    }

    fn migration_plus_dismiss(runtime: &AppRuntime) -> (u16, Value) {
        runtime
            .write_blocking(|conn| {
                prw_updates::Migration::dismiss(conn).or_log("dismiss migration");
            })
            .or_log("dismiss migration");
        (200, json!({"ok": true}))
    }

    pub fn steps(state_dir: &StateDir) -> (u16, Value) {
        (200, prw_loop::Steps::new(state_dir).shown())
    }
}
