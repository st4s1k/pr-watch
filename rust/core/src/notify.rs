//! The notify adapter: one notification, sent through the system's own way. On macOS it is the Swift app's `--notify`
//! (posted in the app's name; a click opens the card); on the other systems a stand-in until the window moves into
//! Tauri. `PRW_NOTIFY_LOG` is the stand-in for tests on every system: each notification is one JSON line in that file.
use std::fs::OpenOptions;
use std::io::Write;

use serde_json::json;

/// The app's own program, where the release puts it.
#[cfg(target_os = "macos")]
const APP: &str = "/Applications/PR Watch.app/Contents/MacOS/PR Watch";

/// One notification: the `title`, the `message`, and `card` (`orders/167`), the PR's card a click opens. Never fails
/// the work: a notification that cannot be sent is lost.
pub fn send(title: &str, message: &str, card: &str) {
    if let Some(log) = std::env::var_os("PRW_NOTIFY_LOG") {
        let line = json!({"title": title, "message": message, "card": card});
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = file.write_all(format!("{line}\n").as_bytes());
        }
        return;
    }
    system(title, message, card);
}

#[cfg(target_os = "macos")]
fn system(title: &str, message: &str, card: &str) {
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
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// The stand-in: Windows and Linux notify after the switch (Tauri).
#[cfg(not(target_os = "macos"))]
fn system(_title: &str, _message: &str, _card: &str) {}
