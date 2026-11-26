#![allow(clippy::disallowed_methods)]
use std::fs::OpenOptions;
use std::io::Write;
#[cfg(any(target_os = "macos", test))]
use std::path::PathBuf;

use serde_json::{json, Value};

#[cfg(any(target_os = "macos", test))]
use crate::here::Here;
use crate::notifier::Notifier;

#[derive(Default)]
struct Extra<'a> {
    subtitle: &'a str,
    url: &'a str,
    group: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    pub subtitle: String,
    pub message: String,
    pub url: String,
    pub group: String,
    pub card: String,
}

pub struct HostNotifier;

impl Notifier for HostNotifier {
    fn send(&self, title: &str, notice: &Notice) {
        let extra = Extra {
            subtitle: &notice.subtitle,
            url: &notice.url,
            group: &notice.group,
        };
        send_with(title, &notice.message, &notice.card, &extra);
    }
}

pub fn send(title: &str, message: &str, card: &str) {
    let notice = Notice {
        message: message.to_string(),
        card: card.to_string(),
        ..Default::default()
    };
    HostNotifier.send(title, &notice);
}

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

#[cfg(not(target_os = "macos"))]
fn system(_line: &Value) {}

#[cfg(test)]
#[path = "tests/notify.rs"]
mod tests;
