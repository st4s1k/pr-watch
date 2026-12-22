use std::sync::Arc;
use std::time::Duration;

use prw_action::action::{Button, FixButton, LoopButton, ReviewButton, SettingsButton};
use prw_answers::actions::{Pressed, RebaseFacts, SwitchPress};
use prw_answers::errors::Reveal;
use prw_answers::logs::LogName;
use prw_answers::refusal::Refusal;
use prw_core::log::{self, OrLog};
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::cardbuttons::CardButtons;
use crate::error::Write;
use crate::keepwrites::{MigrationDismissed, ServePut};
use crate::logacts::LogActs;
use crate::reviewpress::ReviewPress;
use crate::runtime::AppRuntime;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;

const SLOW: Duration = Duration::from_secs(2);

pub struct Buttons;

impl Buttons {
    fn slow_typed(word: &str, key: Option<String>, took: Duration, status: u16) {
        if took < SLOW {
            return;
        }
        let on = key.map_or(String::new(), |key| format!(" {key}"));
        log::action(&format!("press {word}{on}: {} s, {status}", took.as_secs()));
    }

    fn button_word(button: &Button<'_>) -> &'static str {
        match button {
            Button::Loop(one) => one.word().as_str(),
            Button::Quit => "quit",
            Button::RevealLog(_) => "reveal-log",
            Button::RevealLogs => "reveal-logs",
            Button::SupportBundle => "support-bundle",
            Button::RebaseNow { .. } => "rebase-now",
            Button::ConflictSolve(_) => "conflict-solve",
            Button::CheckRerun { .. } => "check-rerun",
            Button::CheckAgain(_) => "check-again",
            Button::MergeAgain(_) => "merge-again",
            Button::TakeWatcher => "take-watcher",
            Button::PauseNoteSeen => "pause-note-seen",
            Button::ProviderNoteSeen => "provider-note-seen",
            Button::MigrationPlusDismiss => "migration-plus-dismiss",
            Button::EndRogue(_) => "end-rogue",
            Button::SessionEnd(_) => "session-end",
            Button::PrStop(_) => "pr-stop",
            Button::PrResume(_) => "pr-resume",
            Button::PrReviewers { .. } => "pr-reviewers",
            Button::Fix(one) => match one {
                FixButton::Send { .. } => "thread-send",
                FixButton::AutoFix { .. } => "thread-autofix",
                FixButton::AutoPush { .. } => "thread-autopush",
                FixButton::Tell { .. } => "thread-tell",
                FixButton::Push(_) => "pr-push",
                FixButton::MarkReady(_) => "pr-ready",
            },
            Button::Review(one) => Self::review_word(one),
            Button::Settings(one) => match one {
                SettingsButton::Interval { .. } => "interval",
                SettingsButton::Hours { .. } => "hours",
                SettingsButton::WhatsNew { .. } => "whats-new",
            },
        }
    }

    fn review_word(button: &ReviewButton<'_>) -> &'static str {
        match button {
            ReviewButton::Now { .. } => "review-now",
            ReviewButton::AutoReview { .. } => "pr-auto-review",
            ReviewButton::QuietMove(_) => "quiet-move",
            ReviewButton::MarkFinding { .. } => "mark-finding",
            ReviewButton::Stop(_) => "review-stop",
            ReviewButton::Close(_) => "review-close",
            ReviewButton::Pause(_) => "review-pause",
            ReviewButton::Resume { .. } => "review-resume",
            ReviewButton::Busy { .. } => "review-busy",
            ReviewButton::Order { .. } | ReviewButton::Move { .. } => "queue-order",
            ReviewButton::AtOnce { .. } => "at-once",
        }
    }

    pub fn press_button_async_blocking(
        runtime: &Arc<AppRuntime>,
        button: Button<'static>,
        from_panel: bool,
    ) -> Result<Pressed, Refusal> {
        let rt = Arc::clone(runtime);
        runtime
            .tokio
            .block_on(Self::press_button_async(&rt, button, from_panel))
    }

    pub async fn press_button_async(
        runtime: &Arc<AppRuntime>,
        button: Button<'static>,
        from_panel: bool,
    ) -> Result<Pressed, Refusal> {
        let begun = clock::begin();
        let word = Self::button_word(&button);
        let key = CardButtons::flight_key(&button);
        let result = match button {
            Button::Loop(loop_btn) => Self::press_loop_async(runtime, loop_btn).await,
            Button::Quit => {
                runtime.request_quit();
                Ok(Pressed::default())
            }
            Button::TakeWatcher => Ok(Pressed {
                message: "the check loop runs in this app: nothing to move".into(),
                busy: None,
            }),
            Button::PauseNoteSeen => Ok(Pressed {
                message: "no pause from before to see".into(),
                busy: None,
            }),
            other => {
                let rt = Arc::clone(runtime);
                return runtime
                    .spawn_beside(move || Self::press_button(&rt, other, from_panel))
                    .await
                    .unwrap_or_else(|_| Err(Refusal::failed("the press broke")));
            }
        };
        if result.is_ok() {
            runtime.nudge();
        }
        let status = match &result {
            Ok(_) => 200,
            Err(r) => r.kind.code(),
        };
        Self::slow_typed(
            word,
            key,
            Duration::from_secs_f64(clock::elapsed(begun)),
            status,
        );
        result
    }

    async fn press_loop_async(
        runtime: &Arc<AppRuntime>,
        button: LoopButton,
    ) -> Result<Pressed, Refusal> {
        let answer = runtime.watcher.act(button).await;
        let ok = answer["ok"] == true;
        let message = answer["message"].as_str().unwrap_or_default().to_string();
        if ok {
            Ok(Pressed {
                message,
                busy: None,
            })
        } else {
            Err(Refusal::conflict(message))
        }
    }

    pub fn press_button(
        runtime: &AppRuntime,
        button: Button<'_>,
        from_panel: bool,
    ) -> Result<Pressed, Refusal> {
        let begun = clock::begin();
        let word = Self::button_word(&button);
        let key = CardButtons::flight_key(&button);
        let starts_check = button.starts_check();
        let result = match button {
            Button::RevealLog(name) => match LogName::parse(name) {
                Some(log) => LogActs::reveal_log_typed(&runtime.state_dir, log),
                None => Err(Refusal::conflict("which log? events or errors")),
            }
            .map(Self::said),
            Button::RevealLogs => LogActs::reveal_logs_typed(&runtime.state_dir).map(Self::said),
            Button::SupportBundle => LogActs::support_bundle_typed(runtime).map(Self::said),
            Button::RebaseNow { .. }
            | Button::ConflictSolve(_)
            | Button::CheckRerun { .. }
            | Button::CheckAgain(_)
            | Button::MergeAgain(_)
            | Button::PrStop(_)
            | Button::PrResume(_)
            | Button::PrReviewers { .. }
            | Button::Fix(_) => Self::held(runtime, button),
            Button::ProviderNoteSeen => Self::provider_note_seen(runtime),
            Button::MigrationPlusDismiss => Self::migration_plus_dismiss(runtime),
            Button::EndRogue(id) => {
                let (status, body) = SessionRoutes::end_rogue(runtime, id);
                Self::session_reply(status, &body)
            }
            Button::SessionEnd(id) => {
                let (status, body) = SessionRoutes::end_session(runtime, id);
                Self::session_reply(status, &body)
            }
            Button::Review(review) => ReviewPress::button_typed(runtime, review),
            Button::Settings(settings) => {
                SettingsPress::button_typed(&runtime.state_dir, settings, from_panel)
                    .map(Self::said)
            }
            Button::Loop(_) | Button::Quit | Button::TakeWatcher | Button::PauseNoteSeen => {
                Err(Refusal::failed("the press broke"))
            }
        }
        .map(|pressed| {
            if starts_check {
                let when = runtime.watcher.ask_check().when();
                Self::said(format!("{} {when}", pressed.message))
            } else {
                pressed
            }
        });
        if result.is_ok() {
            runtime.nudge();
        }
        let status = match &result {
            Ok(_) => 200,
            Err(r) => r.kind.code(),
        };
        Self::slow_typed(
            word,
            key,
            Duration::from_secs_f64(clock::elapsed(begun)),
            status,
        );
        result
    }

    pub fn press_switch(runtime: &AppRuntime, switch: &SwitchPress) -> Result<String, Refusal> {
        SettingsPress::switch_typed(runtime, switch)
    }

    pub fn press_reveal(runtime: &AppRuntime, reveal: Reveal) -> Result<String, Refusal> {
        let result = match reveal {
            Reveal::Logs => LogActs::reveal_logs_typed(&runtime.state_dir),
            Reveal::SupportBundle => LogActs::support_bundle_typed(runtime),
            Reveal::Log(log) => LogActs::reveal_log_typed(&runtime.state_dir, log),
        };
        if result.is_ok() {
            runtime.nudge();
        }
        result
    }

    pub fn rebase_ask_typed(runtime: &AppRuntime, keys: &[String]) -> Result<RebaseFacts, Refusal> {
        let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        let button = Button::RebaseNow {
            keys: refs,
            ask: true,
        };
        match CardButtons::held_button(runtime, button) {
            Ok(Some((true, body))) => {
                runtime.nudge();
                serde_json::from_value(body).map_err(|why| Refusal::failed(why.to_string()))
            }
            Ok(Some((false, body))) => Err(Refusal::bad_input(
                body["message"].as_str().unwrap_or_default(),
            )),
            Ok(None) => Err(Refusal::bad_input("not a press that waits")),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    fn said(message: String) -> Pressed {
        Pressed {
            message,
            busy: None,
        }
    }

    fn session_reply(status: u16, body: &Value) -> Result<Pressed, Refusal> {
        let words = body["message"].as_str().unwrap_or_default().to_string();
        if status < 400 && body["ok"] == true {
            return Ok(Self::said(words));
        }
        Err(match status {
            404 => Refusal::not_found(words),
            409 => Refusal::conflict(words),
            500 => Refusal::failed(words),
            _ => Refusal::bad_input(words),
        })
    }

    fn held(runtime: &AppRuntime, button: Button<'_>) -> Result<Pressed, Refusal> {
        let fix = matches!(button, Button::Fix(_));
        let has_key = CardButtons::flight_key(&button).is_some();
        match CardButtons::held_button(runtime, button) {
            Ok(Some((true, body))) => Ok(Self::said(
                body["message"].as_str().unwrap_or_default().to_string(),
            )),
            Ok(Some((false, body))) => {
                let words = body["message"].as_str().unwrap_or_default().to_string();
                if fix || (has_key && words.ends_with(": already running")) {
                    Err(Refusal::conflict(words))
                } else {
                    Err(Refusal::bad_input(words))
                }
            }
            Ok(None) => Ok(Self::said("not a press that waits".into())),
            Err(why) => Err(Refusal::failed(why.to_string())),
        }
    }

    fn provider_note_seen(runtime: &AppRuntime) -> Result<Pressed, Refusal> {
        let note = ServePut {
            name: "providers_seen",
            value: json!({"seen": ["claude", "agy"], "dismissed": true}).to_string(),
        };
        Self::kept(runtime.write_blocking(note), "providers seen")
    }

    fn migration_plus_dismiss(runtime: &AppRuntime) -> Result<Pressed, Refusal> {
        Self::kept(
            runtime.write_blocking(MigrationDismissed),
            "dismiss migration",
        )
    }

    #[track_caller]
    fn kept(answer: Result<Result<(), Failure>, Write>, what: &str) -> Result<Pressed, Refusal> {
        let kept = match answer {
            Ok(kept) => kept.map_err(|why| why.to_string()),
            Err(why) => Err(why.to_string()),
        };
        kept.as_ref().or_log(what);
        kept.map(|()| Pressed::default()).map_err(Refusal::failed)
    }

    pub fn steps_typed(state_dir: &StateDir) -> Value {
        prw_loop::Steps::new(state_dir).shown()
    }
}
