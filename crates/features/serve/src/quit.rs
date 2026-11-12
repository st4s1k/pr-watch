//! The words that talk to the running prw serve: `prw quit` asks it to stop (its own address, from the db) and waits
//! until its port is free; `prw status|run|shutdown|power-on|reopen` press the same buttons as the page.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use prw_core::action::LoopButton;
use prw_core::power::Power;
use prw_core::statedir::StateDir;
use prw_core::wire::{self, refused, usage, Reply};
use prw_core::{keep, store};
use serde_json::{json, Value};

/// A running prw serve: its address and token.
struct Running {
    port: u16,
    to: SocketAddr,
    token: String,
}

fn running(state_dir: &StateDir) -> Result<Option<Running>, wire::Failure> {
    let conn = store::open(&state_dir.db()).map_err(usage)?;
    let (port, token) = (
        keep::serve_get(&conn, "port")?.and_then(|port| port.parse::<u16>().ok()),
        keep::serve_get(&conn, "token")?,
    );
    let (Some(port), Some(token)) = (port, token) else {
        return Ok(None);
    };
    let to = SocketAddr::from(([127, 0, 0, 1], port));
    Ok(TcpStream::connect_timeout(&to, Duration::from_secs(2))
        .is_ok()
        .then_some(Running { port, to, token }))
}

/// A POST with a JSON body to the running prw serve, as the page makes it; its answer's body.
fn post(serve: &Running, path: &str, body: &str) -> Result<String, wire::Failure> {
    request(serve, "POST", path, body).map(|(_, body)| body)
}

/// `GET path` of the running prw serve, as the page makes it: (the status, the body). Why not, when none runs.
pub fn get(state_dir: &StateDir, path: &str) -> Result<(u16, String), wire::Failure> {
    let serve = running(state_dir)?.ok_or_else(|| {
        refused("prw serve is not running: the page's addresses are read from it")
    })?;
    request(&serve, "GET", path, "")
}

fn request(
    serve: &Running,
    method: &str,
    path: &str,
    body: &str,
) -> Result<(u16, String), wire::Failure> {
    let mut stream = TcpStream::connect_timeout(&serve.to, Duration::from_secs(2))
        .map_err(|why| usage(why.to_string()))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(660)))
        .map_err(|why| usage(why.to_string()))?;
    let (port, token) = (serve.port, &serve.token);
    let join = if path.contains('?') { '&' } else { '?' };
    let text = format!(
        "{method} {path}{join}t={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(text.as_bytes())
        .map_err(|why| usage(why.to_string()))?;
    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or(("", ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    Ok((status, body.to_string()))
}

/// The address of `path` on the running prw serve, with its token: where `prw setup` sends your browser.
pub fn url(state_dir: &StateDir, path: &str) -> Result<String, wire::Failure> {
    let serve = running(state_dir)?.ok_or_else(|| {
        refused("prw serve is not running: open the PR Watch app, or run prw serve")
    })?;
    Ok(format!(
        "http://127.0.0.1:{}{path}?t={}",
        serve.port, serve.token
    ))
}

#[allow(clippy::disallowed_methods)] // stray until app-root
pub fn run(state_dir: &StateDir) -> Reply {
    let Some(serve) = running(state_dir)? else {
        return Ok("prw serve is not running\n".into());
    };
    post(&serve, "/api/quit", "")?;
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
pub fn press(state_dir: &StateDir, button: LoopButton, json: bool) -> Reply {
    let word = button.word().as_str();
    let power = |on: bool| if on { "on" } else { "shut down" };
    let answer: Value = match running(state_dir)? {
        Some(serve) => {
            let body = post(&serve, "/api/action", &json!({"action": word}).to_string())?;
            serde_json::from_str(&body).map_err(|_| usage(format!("prw serve answered: {body}")))?
        }
        None => match button {
            LoopButton::Shutdown | LoopButton::PowerOn => {
                let on = button == LoopButton::PowerOn;
                Power::of(state_dir).set(on)?;
                json!({"ok": true, "message": format!("{word} is kept; prw serve is not running"),
                    "status": {"watcher": {"power": power(on)}}})
            }
            LoopButton::Reopen => json!({"ok": true, "message": "prw serve is not running",
                "status": {"watcher": {"power": power(!Power::of(state_dir).is_off())}}}),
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
