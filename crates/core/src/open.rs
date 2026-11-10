//! The open adapter: a file or a folder shown with the system's own opener (`open` on macOS, `start` on Windows,
//! `xdg-open` on Linux). `PRW_OPEN_LOG` is the stand-in for tests on every system: each call is one JSON line in that
//! file, `{"what": "open" | "reveal", "path": ...}`.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::json;

/// Open `path` with its program.
pub fn path(path: &Path) -> Result<(), String> {
    run("open", path)
}

/// Show `path` where it lives: macOS selects the file in Finder; elsewhere its folder opens.
pub fn reveal(path: &Path) -> Result<(), String> {
    run("reveal", path)
}

fn run(what: &str, target: &Path) -> Result<(), String> {
    if let Some(log) = std::env::var_os("PRW_OPEN_LOG") {
        let line = json!({"what": what, "path": target});
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .map_err(|why| why.to_string())?;
        return file
            .write_all(format!("{line}\n").as_bytes())
            .map_err(|why| why.to_string());
    }
    let mut command = system(what == "reveal", target);
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|why| format!("the system's opener did not start: {why}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "the system's opener failed for {}",
            target.display()
        ))
    }
}

#[cfg(target_os = "macos")]
fn system(reveal: bool, target: &Path) -> Command {
    let mut command = Command::new("open");
    if reveal {
        command.arg("-R");
    }
    command.arg(target);
    command
}

#[cfg(windows)]
fn system(_reveal: bool, target: &Path) -> Command {
    let mut command = Command::new("cmd");
    command.args(["/C", "start", ""]).arg(target);
    command
}

#[cfg(all(not(target_os = "macos"), not(windows)))]
fn system(_reveal: bool, target: &Path) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(target.parent().filter(|_| _reveal).unwrap_or(target));
    command
}
