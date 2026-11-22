//! Can Claude Code be used from this Mac? Its login (`claude auth status`, asked only while background reviews are
//! wanted, kept 10 minutes so a page that checks again does not start `claude` each time) and its servers (any
//! answer to a look at `PRW_CLAUDE_URL`, else `ANTHROPIC_BASE_URL`, else Claude's servers). A failed login check while
//! the servers do not answer is the network, not a logout: `ClaudeNet::gone` says so and the loop pauses.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use crate::config::Settings;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use crate::process::{self, Failed};
use crate::session::env;
use crate::statedir::StateDir;
use crate::{clock, programs};

const LIMIT: Duration = Duration::from_secs(20);
const PROBE: Duration = Duration::from_secs(10);
const KEPT_SECONDS: i64 = 600;
const SERVERS: &str = "https://api.anthropic.com/";
/// What `ClaudeNet::ask` says when there is no `claude` at all: no network can fix it.
const MISSING: &str = "claude is not installed";
/// What `ClaudeNet::ask` says when Claude itself answers that it is logged out: the only case a login fixes.
const LOGGED_OUT: &str = "claude is not logged in";

/// True when a problem line from `ClaudeNet::login_problem` is Claude saying it is logged out (`"loggedIn": false`).
pub fn is_logged_out(why: &str) -> bool {
    why == LOGGED_OUT
}

/// When the login was asked and what came of it (`None`: logged in).
static LAST: Mutex<Option<(i64, Option<String>)>> = Mutex::new(None);
/// The loop waits for Claude's servers.
static WAITING: AtomicBool = AtomicBool::new(false);

/// The login and the servers of Claude Code, asked from one state folder.
pub struct ClaudeNet<'a> {
    state: &'a StateDir,
}

impl<'a> ClaudeNet<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    /// Background reviews are wanted while Automatic review is on (on until the config says off).
    pub fn wanted(&self) -> bool {
        Settings::of(self.state).setting("auto_review")["on"]
            .as_bool()
            .unwrap_or(true)
    }

    /// Asks in the state folder: the process's own folder may be gone (a server started in the bundle an update replaced).
    fn ask(&self) -> Option<String> {
        let Some(claude) = programs::find("claude") else {
            return Some(MISSING.into());
        };
        let mut command = Command::new(claude);
        env::quiet(&mut command)
            .args(["auth", "status"])
            .current_dir(self.state);
        match process::run(command, "claude", LIMIT) {
            Ok(reply) if reply.out.replace(' ', "").contains("\"loggedIn\":false") => {
                Some(LOGGED_OUT.into())
            }
            Ok(_) => None,
            Err(Failed::TimedOut) => Some("claude did not answer in time".into()),
            Err(Failed::Said(why)) => Some(why.split_whitespace().collect::<Vec<_>>().join(" ")),
        }
    }

    /// Why Claude Code cannot be used (None: it can), kept 10 minutes.
    pub fn login_state(&self) -> Option<String> {
        let now = clock::now();
        let mut last = LAST.lock().ok()?;
        match last.as_ref() {
            Some((at, said)) if now - at < KEPT_SECONDS => said.clone(),
            _ => {
                let said = self.ask();
                *last = Some((now, said.clone()));
                said
            }
        }
    }

    /// Why Claude Code cannot be used (None: it can, or background reviews are not wanted).
    pub fn login_problem(&self) -> Option<String> {
        self.wanted().then(|| self.login_state()).flatten()
    }
}

fn url() -> String {
    ["PRW_CLAUDE_URL", "ANTHROPIC_BASE_URL"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|url| !url.is_empty()))
        .unwrap_or_else(|| SERVERS.into())
}

/// True when Claude's servers answer at all: a 404, or a TLS handshake a proxy refused, is an answer.
pub fn servers_answer() -> bool {
    let Ok(client) = reqwest::blocking::Client::builder().timeout(PROBE).build() else {
        return true;
    };
    match client.get(url()).send() {
        Ok(_) => true,
        Err(failure) => {
            let mut chain = failure.to_string();
            let mut source = std::error::Error::source(&failure);
            while let Some(inner) = source {
                chain = format!("{chain} {inner}");
                source = inner.source();
            }
            let chain = chain.to_lowercase();
            !failure.is_timeout()
                && ["certificate", "tls", "ssl"]
                    .iter()
                    .any(|w| chain.contains(w))
        }
    }
}

impl ClaudeNet<'_> {
    /// True while the loop should wait for Claude: the login check fails (not for a missing `claude`) and the servers do
    /// not answer. Once waiting, the servers alone decide, and the next login check asks again.
    pub fn gone(&self) -> bool {
        if WAITING.load(Ordering::SeqCst) {
            if !servers_answer() {
                return true;
            }
            WAITING.store(false, Ordering::SeqCst);
            if let Ok(mut last) = LAST.lock() {
                *last = None;
            }
            return false;
        }
        let failing = self.login_problem().is_some_and(|why| why != MISSING);
        let away = failing && !servers_answer();
        WAITING.store(away, Ordering::SeqCst);
        away
    }
}
