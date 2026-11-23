//! The words that talk to the running prw serve: `prw quit` asks it to stop (its own address, from the db) and waits
//! until its port is free; `prw status|run|shutdown|power-on|reopen` press the same buttons as the page.
use std::net::TcpStream;
use std::time::{Duration, Instant};

use prw_core::action::LoopButton;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::wire::{self, refused, usage, Reply};
use serde_json::{json, Value};

use crate::running::Running;

/// The running prw serve of one settings folder, reached through the db's port and token.
pub struct Serve<'a>(&'a StateDir);

impl<'a> Serve<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    /// `GET path` of the running prw serve, as the page makes it: (the status, the body). Why not, when none runs.
    pub fn get(&self, path: &str) -> Result<(u16, String), wire::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: the page's addresses are read from it")
        })?;
        serve.request("GET", path, "")
    }

    /// `POST path` with a JSON body to the running prw serve: (the status, the body). Why not, when none runs.
    pub fn post(&self, path: &str, body: &str) -> Result<(u16, String), wire::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: the page's addresses are read from it")
        })?;
        serve.request("POST", path, body)
    }

    /// The address of `path` on the running prw serve, with its token: where `prw setup` sends your browser.
    pub fn url(&self, path: &str) -> Result<String, wire::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: open the PR Watch app, or run prw serve")
        })?;
        Ok(serve.url(path))
    }

    /// The app's stream (`/api/stream?app=1`), held open until serve ends it or goes quiet: while it is open, serve knows an app is
    /// there and does not open one. Why not, when none runs.
    pub fn hold_app(&self) -> Result<(), wire::Failure> {
        let serve = Running::find(self.0)?
            .ok_or_else(|| refused("prw serve is not running: nothing to hold"))?;
        serve.hold("/api/stream?app=1", Duration::from_secs(45))
    }

    /// `prw ui-kit`: asks the app to show the UI kit in its own window. Why not, when no app is open.
    pub fn ui_kit(&self) -> Result<(), wire::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: open the PR Watch app, or run prw serve")
        })?;
        let (status, body) = serve.request("POST", "/api/app/ui-kit", "")?;
        if status == 200 {
            return Ok(());
        }
        let said: Value = serde_json::from_str(&body).unwrap_or_default();
        Err(refused(
            said["message"].as_str().unwrap_or("the app did not answer"),
        ))
    }

    /// `prw quit`: asks the running one to stop and waits until its port is free.
    #[allow(clippy::disallowed_methods)] // stray until app-root
    pub fn quit(&self) -> Reply {
        let Some(serve) = Running::find(self.0)? else {
            return Ok("prw serve is not running\n".into());
        };
        serve.post("/api/quit", "")?;
        let ends = Instant::now() + Duration::from_secs(10);
        while Instant::now() < ends {
            if TcpStream::connect_timeout(&serve.to, Duration::from_millis(200)).is_err() {
                return Ok("prw serve stopped\n".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(usage(format!(
            "prw serve on port {} did not stop within 10 s",
            serve.port
        )))
    }

    /// `prw status|run|shutdown|power-on|reopen [--json]`: the same button as the page's. With no prw serve running,
    /// Shut down and Power on are kept for its next start; the others need it.
    pub fn press(&self, button: LoopButton, json: bool) -> Reply {
        let word = button.word().as_str();
        let power = |on: bool| if on { "on" } else { "shut down" };
        let answer: Value = match Running::find(self.0)? {
            Some(serve) => {
                let body = serve.post("/api/action", &json!({"action": word}).to_string())?;
                serde_json::from_str(&body)
                    .map_err(|_| usage(format!("prw serve answered: {body}")))?
            }
            None => match button {
                LoopButton::Shutdown | LoopButton::PowerOn => {
                    let on = button == LoopButton::PowerOn;
                    Power::of(self.0).set(on)?;
                    json!({"ok": true, "message": format!("{word} is kept; prw serve is not running"),
                        "status": {"watcher": {"power": power(on)}}})
                }
                LoopButton::Reopen => json!({"ok": true, "message": "prw serve is not running",
                    "status": {"watcher": {"power": power(!Power::of(self.0).is_off())}}}),
                LoopButton::Run | LoopButton::Status => {
                    return Err(refused("prw serve is not running"))
                }
            },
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
