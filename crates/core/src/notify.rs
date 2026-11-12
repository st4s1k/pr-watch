//! The notify adapter: one notification, sent through the system's own way. On macOS it is the Swift app's `--notify`
//! (posted in the app's name; a click opens the card or the link); on the other systems a stand-in until the window
//! moves into Tauri. `PRW_NOTIFY_LOG` is the stand-in for tests on every system: each notification is one JSON line in
//! that file.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs::OpenOptions;
use std::io::Write;

use serde_json::{json, Value};

/// The app's own program, where the release puts it.
#[cfg(target_os = "macos")]
const APP: &str = "/Applications/PR Watch.app/Contents/MacOS/PR Watch";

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

impl Extra<'_> {
    /// The app's options for it: `--subtitle`, `--url`, `--group`, each only when it is set.
    #[cfg(target_os = "macos")]
    fn options(&self) -> Vec<&str> {
        [
            ("--subtitle", self.subtitle),
            ("--url", self.url),
            ("--group", self.group),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .flat_map(|(name, value)| [name, value])
        .collect()
    }
}

/// One notification a check leaves to be sent: `subtitle` under the title, `message`, the `url` a click opens, and the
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

/// The same with a subtitle, a link and a group.
fn send_with(title: &str, message: &str, card: &str, extra: &Extra) {
    if let Some(log) = std::env::var_os("PRW_NOTIFY_LOG") {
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
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
        return;
    }
    system(title, message, card, extra);
}

#[cfg(target_os = "macos")]
fn system(title: &str, message: &str, card: &str, extra: &Extra) {
    use std::process::{Command, Stdio};
    let _ = Command::new(APP)
        .args([
            "--notify",
            "--title",
            title,
            "--message",
            message,
            "--card",
            card,
        ])
        .args(extra.options())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// The stand-in: Windows and Linux notify after the switch (Tauri).
#[cfg(not(target_os = "macos"))]
fn system(_title: &str, _message: &str, _card: &str, _extra: &Extra) {}
