use std::net::TcpStream;
use std::time::Duration;

use prw_action::action::LoopButton;
use prw_action::wire;
use prw_store::power::Power;
use prw_types::failure::{refused, usage, Reply};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::running::Running;

pub struct Serve<'a>(&'a StateDir);

impl<'a> Serve<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Self(state_dir)
    }

    pub fn get(&self, path: &str) -> Result<(u16, String), prw_types::failure::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: the page's addresses are read from it")
        })?;
        serve.request("GET", path, "")
    }

    pub fn read(&self, path: &str) -> Result<String, prw_types::failure::Failure> {
        let (status, body) = self.get(path)?;
        if status == 200 {
            Ok(body)
        } else {
            Err(refused(format!("{path} answered {status}: {body}")))
        }
    }

    pub fn post(
        &self,
        path: &str,
        body: &str,
    ) -> Result<(u16, String), prw_types::failure::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: the page's addresses are read from it")
        })?;
        serve.request("POST", path, body)
    }

    pub fn url(&self, path: &str) -> Result<String, prw_types::failure::Failure> {
        let serve = Running::find(self.0)?.ok_or_else(|| {
            refused("prw serve is not running: open the PR Watch app, or run prw serve")
        })?;
        Ok(serve.url(path))
    }

    pub fn hold_app(&self) -> Result<(), prw_types::failure::Failure> {
        let serve = Running::find(self.0)?
            .ok_or_else(|| refused("prw serve is not running: nothing to hold"))?;
        serve.hold("/api/stream?app=1", Duration::from_secs(45))
    }

    pub fn watch_stream(
        &self,
        on_data: impl FnMut(&str) -> bool,
    ) -> Result<(), prw_types::failure::Failure> {
        let serve = Running::find(self.0)?
            .ok_or_else(|| refused("prw serve is not running: nothing to watch"))?;
        serve.watch("/api/stream", Duration::from_secs(45), on_data)
    }

    pub fn quit(&self) -> Reply {
        let Some(serve) = Running::find(self.0)? else {
            return Ok("prw serve is not running\n".into());
        };
        serve.post("/api/quit", "")?;
        let began = prw_types::clock::begin();
        while began.elapsed() < Duration::from_secs(10) {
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
