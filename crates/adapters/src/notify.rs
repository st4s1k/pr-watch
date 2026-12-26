use std::fs::OpenOptions;
use std::io::Write;
#[cfg(any(target_os = "macos", test))]
use std::path::PathBuf;

use serde_json::{json, Value};

#[cfg(any(target_os = "macos", test))]
use prw_core::here::Here;
#[cfg(any(target_os = "macos", test))]
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::notify::Notice;

#[derive(Default)]
struct Extra<'a> {
    subtitle: &'a str,
    url: &'a str,
    group: &'a str,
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
            if let Err(why) = file.write_all(format!("{line}\n").as_bytes()) {
                tracing::warn!(%why, "could not write notification log");
            }
        }
        return;
    }
    system(&line);
}

#[cfg(any(target_os = "macos", test))]
fn program(here: &Here) -> Option<PathBuf> {
    here.program().unwrap_or_else(|why| {
        log::action(&format!("notification not shown: {why}"));
        None
    })
}

#[cfg(target_os = "macos")]
const NOTIFY_LIMIT: Duration = Duration::from_secs(10);
#[cfg(any(target_os = "macos", all(test, unix)))]
use std::path::Path;
#[cfg(any(target_os = "macos", all(test, unix)))]
use std::time::Duration;

#[cfg(any(target_os = "macos", all(test, unix)))]
fn run_system(program: &Path, line: &Value, limit: Duration) {
    let mut command = std::process::Command::new(program);
    command.args(["window", "notify", &line.to_string()]);
    if let Err(why) = prw_core::process::run_quiet(command, "notify", limit) {
        tracing::warn!(%why, "notification command failed");
    }
}

#[cfg(target_os = "macos")]
fn system(line: &Value) {
    let Some(program) = Here::find().ok().and_then(|here| program(&here)) else {
        return;
    };
    run_system(&program, line, NOTIFY_LIMIT);
}

#[cfg(not(target_os = "macos"))]
fn system(_line: &Value) {}

#[cfg(test)]
#[path = "tests/notify.rs"]
mod tests;
