//! The words of a session's host and your terminal: `host`, `attach`, `send`, `screen`, `sessions`. The work is
//! prw-core's session module; this file turns words into calls and answers into text or JSON.
use std::path::Path;

use prw_core::session::{attach, client, start};
use prw_core::wire::{json, refused, usage, Args, Reply};
use serde_json::{json, Value};

/// `prw host <id> [--job ..] [--ticket ..] [--pr ..] -- <command>`
pub fn host(state_dir: &Path, args: &Args, id: &str, command: &[String]) -> Reply {
    let job = start::Job {
        job: args.flag("--job").unwrap_or_default(),
        ticket: args.flag("--ticket").unwrap_or_default(),
        pr: args.flag("--pr").unwrap_or_default(),
    };
    start::run(state_dir, id, &job, command).map_err(usage)?;
    Ok(format!("session {id} started\n"))
}

/// `prw attach <id>`: ends when you detach; exits with the program's own code when it ended.
pub fn attach(state_dir: &Path, id: &str) -> Reply {
    match attach::run(state_dir, id).map_err(refused)? {
        Some(0) | None => Ok(String::new()),
        Some(code) => Err(refused(format!("session {id} ended with code {code}"))),
    }
}

/// `prw send <id> <text>`
pub fn send(state_dir: &Path, id: &str, text: &str) -> Reply {
    client::send(state_dir, id, text).map_err(refused)?;
    Ok(format!("sent to {id}\n"))
}

/// `prw screen <id> [--json]`
pub fn screen(state_dir: &Path, args: &Args, id: &str) -> Reply {
    let screen = client::screen(state_dir, id).map_err(refused)?;
    if args.json() {
        return Ok(json(screen));
    }
    let lines = screen["lines"].as_array().into_iter().flatten();
    Ok(lines
        .filter_map(Value::as_str)
        .map(|line| format!("{line}\n"))
        .collect())
}

/// `prw sessions [--json]`: id, job, ticket, PR, since, attached or not.
pub fn list(state_dir: &Path, args: &Args) -> Reply {
    let sessions = client::list(state_dir);
    if args.json() {
        return Ok(json(json!({ "sessions": sessions })));
    }
    let field = |session: &Value, name: &str| session[name].as_str().unwrap_or("-").to_string();
    Ok(sessions
        .iter()
        .map(|session| {
            let attached = if session["attached"] == true {
                "attached"
            } else {
                "detached"
            };
            format!(
                "{}  {}  {}  {}  {}  {attached}\n",
                field(session, "id"),
                field(session, "job"),
                field(session, "ticket"),
                field(session, "pr"),
                field(session, "since"),
            )
        })
        .collect())
}
