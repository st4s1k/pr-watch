//! The open adapter: a file or a folder shown with the system's own opener (`open` on macOS, `start` on Windows,
//! `xdg-open` on Linux). `PRW_OPEN_LOG` is the stand-in for tests on every system: each call is one JSON line in that
//! file, `{"what": "open" | "reveal", "path": ...}`.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::json;

use crate::error::Error;

/// Open `path` with its program.
pub fn path(path: &Path) -> Result<(), Error> {
    run("open", path)
}

/// Show `path` where it lives: macOS selects the file in Finder; elsewhere its folder opens.
pub fn reveal(path: &Path) -> Result<(), Error> {
    run("reveal", path)
}

fn run(what: &str, target: &Path) -> Result<(), Error> {
    if let Some(log) = std::env::var_os("PRW_OPEN_LOG") {
        let line = json!({"what": what, "path": target});
        let mut file = OpenOptions::new().create(true).append(true).open(log)?;
        return Ok(file.write_all(format!("{line}\n").as_bytes())?);
    }
    let mut command = system(what == "reveal", target);
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(Error::OpenerNotStarted)?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::OpenerFailed(target.to_path_buf()))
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
