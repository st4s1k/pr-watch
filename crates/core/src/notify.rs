//! The notify adapter: one notification, sent through the system's own way. On macOS it is the app's own `window notify`
//! (posted in the app's name; a click opens the card or the link); on the other systems a stand-in until the window
//! moves to them. `PRW_NOTIFY_LOG` is the stand-in for tests on every system: each notification is one JSON line in
//! that file.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs::OpenOptions;
use std::io::Write;
#[cfg(any(target_os = "macos", test))]
use std::path::PathBuf;

use serde_json::{json, Value};

#[cfg(any(target_os = "macos", test))]
use crate::here::Here;

/// What a notification can carry besides its title and message; an empty one is left out.
#[derive(Default)]
struct Extra<'a> {
    /// The line under the title.
    subtitle: &'a str,
    /// A link a click opens (a `card` wins).
    url: &'a str,
    /// A notification of the same group replaces the older one.
    group: &'a str,
}

/// One notification checks leave to be sent: `subtitle` under the title, `message`, the `url` a click opens, and the
/// `group` it shares with its owner's other one (the newer replaces the older).
pub struct Notice {
    pub subtitle: String,
    pub message: String,
    pub url: String,
    pub group: String,
}

impl Notice {
    /// Sends it under `title`.
    pub fn send(&self, title: &str) {
        let extra = Extra {
            subtitle: &self.subtitle,
            url: &self.url,
            group: &self.group,
        };
        send_with(title, &self.message, "", &extra);
    }
}

/// One notification: the `title`, the `message`, and `card` (`orders/167`), the PR's card a click opens. Never fails
/// the work: a notification that cannot be sent is lost.
pub fn send(title: &str, message: &str, card: &str) {
    send_with(title, message, card, &Extra::default());
}

/// The notification as one JSON text, what the log keeps and what the app is told; an empty extra is left out.
fn line(title: &str, message: &str, card: &str, extra: &Extra) -> Value {
    let mut line = json!({"title": title, "message": message, "card": card});
    for (name, value) in [
        ("subtitle", extra.subtitle),
        ("url", extra.url),
        ("group", extra.group),
    ] {
        if !value.is_empty() {
            line[name] = Value::from(value);
        }
    }
    line
}

/// The same with a subtitle, a link and a group.
fn send_with(title: &str, message: &str, card: &str, extra: &Extra) {
    let line = line(title, message, card, extra);
    if let Some(log) = std::env::var_os("PRW_NOTIFY_LOG") {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
        return;
    }
    system(&line);
}

/// The program of the app this copy of PR Watch is in, `Contents/MacOS/PR Watch`; none for a git checkout, which has no app. Never a
/// fixed path: a test or a build must not start the app that is installed.
#[cfg(any(target_os = "macos", test))]
fn program(here: &Here) -> Option<PathBuf> {
    let program = here.app.as_ref()?.join("Contents/MacOS/PR Watch");
    program.is_file().then_some(program)
}

#[cfg(target_os = "macos")]
fn system(line: &Value) {
    use std::process::{Command, Stdio};
    let Some(program) = Here::find().ok().and_then(|here| program(&here)) else {
        return;
    };
    let _ = Command::new(program)
        .args(["window", "notify", &line.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// The stand-in: Windows and Linux notify after the move.
#[cfg(not(target_os = "macos"))]
fn system(_line: &Value) {}

#[cfg(test)]
#[path = "tests/notify.rs"]
mod tests;
