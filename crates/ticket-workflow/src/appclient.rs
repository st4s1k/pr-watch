use std::time::Duration;

use prw_action::action::LoopButton;
use prw_action::wire;
use prw_core::here::Here;
use prw_core::open::Target;
use prw_core::patience::Patience;
use prw_store::applock::AppLock;
use prw_store::asks::{Ask, Asks};
use prw_store::power::Power;
use prw_store::store::Store;
use prw_store::Role;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure, Reply};
use prw_types::statedir::StateDir;
use prw_types::window::Window;
use serde_json::{json, Value};

const QUIT_ANSWER_WAIT: Duration = Duration::from_secs(5);
const PRESS_WAIT: Duration = Duration::from_secs(30);
const QUIET_WAIT: Duration = Duration::from_secs(5);

pub struct AppClient<'a>(&'a StateDir);

impl<'a> AppClient<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    pub fn open_after_update(&self, window: Option<Window>) -> Reply {
        let window = window.unwrap_or(Window::Hidden);
        let bundle = Here::find()
            .map_err(|why| usage(why.to_string()))?
            .app
            .ok_or_else(|| refused("no app to open: PR Watch runs from a checkout"))?;
        Target(&bundle)
            .app_now(window, self.0)
            .map_err(|why| refused(format!("the app did not open: {why}")))?;
        Ok(format!("PR Watch opened {}\n", window.word()))
    }

    pub fn quit(&self) -> Reply {
        if !AppLock::is_running(self.0)? {
            return Ok("PR Watch is not running\n".into());
        }
        let _ = self.send_quit(&json!({}))?;
        Self::wait_stopped(
            || AppLock::is_running(self.0),
            std::thread::sleep,
            |line| eprintln!("{line}"),
        )
    }

    pub fn quit_for_uninstall(&self) -> Result<Option<String>, Failure> {
        if !AppLock::is_running(self.0)? {
            return Ok(Self::login_item_not_running());
        }
        let answer = self.send_quit(&json!({"uninstall": true}))?;
        let _ = Self::wait_stopped(
            || AppLock::is_running(self.0),
            std::thread::sleep,
            |line| eprintln!("{line}"),
        )?;
        Ok(Self::login_item_line(&answer))
    }

    fn send_quit(&self, body: &Value) -> Result<Value, Failure> {
        let db = Store::open_cli(self.0, Role::TicketWorkflow).map_err(usage)?;
        let asks = Asks::on(&db);
        let id = asks.enqueue(Ask::Quit, body, &clock::stamp(clock::now()))?;
        let answer = asks
            .wait_answer(id, QUIT_ANSWER_WAIT)?
            .ok_or_else(|| usage("PR Watch did not answer quit"))?;
        Ok(answer.body)
    }

    fn login_item_not_running() -> Option<String> {
        if cfg!(target_os = "macos") {
            Some(
                "login item: PR Watch does not run, so it stays until the app is in the Trash; \
                 turn it off in System Settings, General, Login Items"
                    .into(),
            )
        } else {
            None
        }
    }

    fn login_item_line(answer: &Value) -> Option<String> {
        let item = answer.get("login_item")?;
        if item.get("removed").and_then(Value::as_bool) == Some(true) {
            return Some("login item: removed".into());
        }
        let why = item
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        Some(format!("login item: not removed: {why}"))
    }

    fn wait_stopped(
        mut is_running: impl FnMut() -> Result<bool, Failure>,
        mut pause: impl FnMut(Duration),
        mut say: impl FnMut(&str),
    ) -> Reply {
        let limit = Patience::RESTART.limit().as_secs();
        let mut running = Ok(true);
        let mut waited = Duration::ZERO;
        let mut said = false;
        Patience::RESTART.until(
            || {
                running = is_running();
                !matches!(running, Ok(true))
            },
            |poll| {
                if waited >= QUIET_WAIT && !said {
                    said = true;
                    say(&format!(
                        "PR Watch is still stopping: it waits for the running check, or another job, to end. \
                         This takes at most {limit} s; there is no need to end it by hand."
                    ));
                }
                pause(poll);
                waited += poll;
            },
        );
        if running? {
            return Err(usage(format!("PR Watch did not stop within {limit} s")));
        }
        Ok("PR Watch stopped\n".into())
    }

    pub fn press(&self, button: LoopButton, json: bool) -> Reply {
        let word = button.word().as_str();
        let power = |on: bool| if on { "on" } else { "shut down" };
        let answer: Value = if AppLock::is_running(self.0)? {
            let db = Store::open_cli(self.0, Role::TicketWorkflow).map_err(usage)?;
            let ask = match button {
                LoopButton::Status => Ask::Status,
                LoopButton::Shutdown => Ask::Shutdown,
                LoopButton::PowerOn => Ask::PowerOn,
                LoopButton::Reopen => Ask::Reopen,
                LoopButton::Run => Ask::Run,
            };
            let asks = Asks::on(&db);
            let id = asks.enqueue(ask, &json!({}), &clock::stamp(clock::now()))?;
            let reply = asks
                .wait_answer(id, PRESS_WAIT)?
                .ok_or_else(|| usage(format!("PR Watch did not answer {word}")))?;
            reply.body
        } else {
            match button {
                LoopButton::Shutdown | LoopButton::PowerOn => {
                    let on = button == LoopButton::PowerOn;
                    Power::of(self.0).set(on)?;
                    json!({
                        "ok": true,
                        "message": format!("{word} is kept; PR Watch is not running"),
                        "status": {"watcher": {"power": power(on)}},
                    })
                }
                LoopButton::Reopen => json!({
                    "ok": true,
                    "message": "PR Watch is not running",
                    "status": {"watcher": {"power": power(!Power::of(self.0).is_off())}},
                }),
                LoopButton::Run | LoopButton::Status => {
                    return Err(refused("PR Watch is not running"))
                }
            }
        };
        let message = answer["message"].as_str().unwrap_or_default().to_string();
        let ok = answer["ok"] == true;
        let reply = if json {
            wire::json(answer)
        } else {
            format!("{message}\n")
        };
        if ok || button == LoopButton::Status {
            Ok(reply)
        } else {
            Err(refused(message))
        }
    }
}

#[cfg(test)]
#[path = "tests/appclient.rs"]
mod tests;
