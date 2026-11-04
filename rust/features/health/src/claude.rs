//! Is Claude Code logged in? `claude auth status`, asked only while background reviews are wanted, and kept 10
//! minutes so a page that checks again does not start `claude` each time.
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use prw_core::process::{self, Failed};
use prw_core::{clock, programs, settings};

use crate::Problem;

const LIMIT: Duration = Duration::from_secs(20);
const KEPT_SECONDS: i64 = 600;

/// When it was asked and what came of it (`None`: logged in).
static LAST: Mutex<Option<(i64, Option<String>)>> = Mutex::new(None);

/// Background reviews are wanted while Automatic review is on (on until the config says off).
fn wanted(state_dir: &Path) -> bool {
    settings::setting(state_dir, "auto_review")["on"]
        .as_bool()
        .unwrap_or(true)
}

fn ask() -> Option<String> {
    let Some(claude) = programs::find("claude") else {
        return Some("claude is not installed".into());
    };
    let mut command = Command::new(claude);
    command.args(["auth", "status"]);
    match process::run(command, "claude", LIMIT) {
        Ok(reply) if reply.out.replace(' ', "").contains("\"loggedIn\":false") => {
            Some("claude is not logged in".into())
        }
        Ok(_) => None,
        Err(Failed::TimedOut) => Some("claude did not answer in time".into()),
        Err(Failed::Said(why)) => Some(why.split_whitespace().collect::<Vec<_>>().join(" ")),
    }
}

pub fn problem(state_dir: &Path) -> Option<Problem> {
    if !wanted(state_dir) {
        return None;
    }
    let now = clock::now();
    let said = {
        let mut last = LAST.lock().ok()?;
        match last.as_ref() {
            Some((at, said)) if now - at < KEPT_SECONDS => said.clone(),
            _ => {
                let said = ask();
                *last = Some((now, said.clone()));
                said
            }
        }
    };
    said.map(|why| Problem::new("claude", format!("Claude Code cannot be used: {why}")))
}
