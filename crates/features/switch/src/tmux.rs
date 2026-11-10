//! The old app's tmux server (`tmux -L pr-watch`): its review and fix sessions ran there. prw runs its sessions in
//! its own host, so the server is ended, but only once no session of it is at work; one at work waits for the next
//! start of prw serve. The second step that cannot be taken back.
use std::process::Command;
use std::time::Duration;

use prw_core::process;
use prw_core::programs;

const SERVER: &str = "pr-watch";
const LIMIT: Duration = Duration::from_secs(30);
/// On Claude Code's spinner line while it works.
const WORKING: &str = "esc to interrupt";

/// What the step did: its line, and the word kept for the next start (`waiting`, `ended`); None when there is no
/// old server.
pub struct Step {
    pub line: String,
    pub state: Option<&'static str>,
}

#[allow(clippy::disallowed_methods)] // stray: no owner item yet
fn call(args: &[&str]) -> Result<String, ()> {
    let tmux = programs::find("tmux").ok_or(())?;
    let mut command = Command::new(tmux);
    command.args(["-L", SERVER]).args(args);
    process::run(command, "tmux", LIMIT)
        .map(|reply| reply.out)
        .map_err(|_| ())
}

/// The sessions of the old server that show Claude Code at work.
fn working(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            call(&["capture-pane", "-p", "-t", &format!("={name}:")])
                .is_ok_and(|screen| screen.contains(WORKING))
        })
        .map(|name| name.to_string())
        .collect()
}

pub fn end(dry: bool) -> Step {
    let Ok(listed) = call(&["list-sessions", "-F", "#{session_name}"]) else {
        return Step {
            line: "old tmux server: none".into(),
            state: None,
        };
    };
    let names: Vec<&str> = listed.lines().filter(|name| !name.is_empty()).collect();
    let busy = working(&names);
    if !busy.is_empty() {
        return Step {
            line: format!(
                "old tmux server: left, {} still at work; it ends at prw's next start",
                busy.join(", ")
            ),
            state: Some("waiting"),
        };
    }
    if dry {
        return Step {
            line: format!("old tmux server: would end ({} sessions)", names.len()),
            state: None,
        };
    }
    match call(&["kill-server"]) {
        Ok(_) => Step {
            line: format!("old tmux server: ended ({} sessions)", names.len()),
            state: Some("ended"),
        },
        Err(()) => Step {
            line: "old tmux server: not ended; tmux refused".into(),
            state: Some("waiting"),
        },
    }
}
