//! The open adapter: a file or a folder shown with the system's own opener (`open` on macOS, `start` on Windows,
//! `xdg-open` on Linux). `PRW_OPEN_LOG` is the stand-in for tests on every system: each call is one JSON line in that
//! file, `{"what": "open" | "reveal" | "app", "path": ...}`.
#![allow(clippy::disallowed_methods)] // core owns the outside world
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

use crate::OpenError;

/// Open `path` with its program.
pub fn path(path: &Path) -> Result<(), OpenError> {
    run("open", path)
}

/// Show `path` where it lives: macOS selects the file in Finder; elsewhere its folder opens.
pub fn reveal(path: &Path) -> Result<(), OpenError> {
    run("reveal", path)
}

/// Whether the app's window shows when it opens again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Shown,
    Hidden,
}

impl Window {
    pub fn word(self) -> &'static str {
        match self {
            Window::Shown => "shown",
            Window::Hidden => "hidden",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "shown" => Some(Window::Shown),
            "hidden" => Some(Window::Hidden),
            _ => None,
        }
    }
}

/// Open the app `bundle` in the background, its window `window`. macOS waits for `open`; elsewhere the app starts
/// detached.
pub fn app(bundle: &Path, window: Window) -> Result<(), OpenError> {
    if let Some(done) = logged(json!({"what": "app", "path": bundle, "window": window.word()})) {
        return done;
    }
    start_app(bundle, window)
}

/// The test stand-in: the call as one line of `PRW_OPEN_LOG`; None when no log is set.
fn logged(line: Value) -> Option<Result<(), OpenError>> {
    let log = std::env::var_os("PRW_OPEN_LOG")?;
    let write = || -> Result<(), OpenError> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .map_err(|why| OpenError::Io {
                step: "the open log is not opened",
                why,
            })?;
        file.write_all(format!("{line}\n").as_bytes())
            .map_err(|why| OpenError::Io {
                step: "the open log is not written",
                why,
            })
    };
    Some(write())
}

#[cfg(target_os = "macos")]
fn start_app(bundle: &Path, window: Window) -> Result<(), OpenError> {
    let status = Command::new("open")
        .arg("-g")
        .arg(bundle)
        .args(["--args", "--relaunched", window.word()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(OpenError::OpenerNotStarted)?;
    if status.success() {
        Ok(())
    } else {
        Err(OpenError::OpenerFailed(bundle.to_path_buf()))
    }
}

#[cfg(not(target_os = "macos"))]
fn start_app(bundle: &Path, window: Window) -> Result<(), OpenError> {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", ""]).arg(bundle);
        command
    } else {
        Command::new(bundle)
    };
    command
        .args(["--relaunched", window.word()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
        .spawn()
        .map(|_| ())
        .map_err(OpenError::OpenerNotStarted)
}

fn run(what: &str, target: &Path) -> Result<(), OpenError> {
    if let Some(done) = logged(json!({"what": what, "path": target})) {
        return done;
    }
    let mut command = system(what == "reveal", target);
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(OpenError::OpenerNotStarted)?;
    if status.success() {
        Ok(())
    } else {
        Err(OpenError::OpenerFailed(target.to_path_buf()))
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
