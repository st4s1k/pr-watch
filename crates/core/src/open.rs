use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use crate::process::{self, Failed};
use crate::OpenError;
use prw_types::window::Window;

const OPEN_LIMIT: Duration = Duration::from_secs(10);
const RELAUNCH_WAIT: Duration = Duration::from_secs(30);
const RELAUNCH_POLL: Duration = Duration::from_millis(200);

pub struct Target<'a>(pub &'a Path);

impl Target<'_> {
    pub fn open(&self) -> Result<(), OpenError> {
        run("open", self.0)
    }

    pub fn reveal(&self) -> Result<(), OpenError> {
        run("reveal", self.0)
    }

    pub fn app(&self, window: Window) -> Result<(), OpenError> {
        let bundle = self.0;
        if let Some(done) = logged(&json!({"what": "app", "path": bundle, "window": window.word()}))
        {
            return done;
        }
        start_app(bundle, window)
    }

    #[cfg(target_os = "macos")]
    pub fn app_command(&self, window: Window) -> Command {
        let mut command = Command::new("open");
        command
            .arg("-g")
            .arg(self.0)
            .args(["--args", "--relaunched", window.word()]);
        command
    }

    pub fn waiter_command(
        &self,
        window: Window,
        old_pid: u32,
        exe_name: &std::ffi::OsStr,
    ) -> Command {
        let mut command = Command::new(self.0.join("Contents/MacOS").join(exe_name));
        command
            .args(["window", "--after-pid", &old_pid.to_string()])
            .args(["--relaunched", window.word()]);
        command
    }

    pub fn relaunch_after(&self, window: Window, old_pid: u32) -> Result<(), OpenError> {
        wait_then(
            old_pid,
            &|pid| prw_types::computer::Computer::alive(pid),
            &std::thread::sleep,
            || run_opener(self.app_command(window), self.0, OPEN_LIMIT),
        )
    }

    #[cfg(not(target_os = "macos"))]
    pub fn app_command(&self, window: Window) -> Command {
        self.folder_app_command(window, std::env::consts::EXE_SUFFIX)
    }

    pub fn folder_app_command(&self, window: Window, exe_suffix: &str) -> Command {
        let program = if self.0.is_dir() {
            self.0.join(format!("pr-watch-app{exe_suffix}"))
        } else {
            self.0.to_path_buf()
        };
        let mut command = Command::new(program);
        command.args(["--relaunched", window.word()]);
        command
    }
}

fn logged(line: &Value) -> Option<Result<(), OpenError>> {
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

pub fn bundle_of(exe: &Path) -> Option<std::path::PathBuf> {
    Some(exe.parent()?.parent()?.parent()?.to_path_buf())
}

fn wait_then<T>(
    pid: u32,
    alive: &dyn Fn(u32) -> bool,
    pause: &dyn Fn(Duration),
    then: impl FnOnce() -> T,
) -> T {
    let polls = RELAUNCH_WAIT.as_millis() / RELAUNCH_POLL.as_millis();
    for _ in 0..polls {
        if !alive(pid) {
            break;
        }
        pause(RELAUNCH_POLL);
    }
    then()
}

fn run_opener(command: Command, target: &Path, limit: Duration) -> Result<(), OpenError> {
    match process::run_quiet(command, "open", limit) {
        Ok(()) => Ok(()),
        Err(Failed::TimedOut) => Err(OpenError::TimedOut(target.to_path_buf())),
        Err(Failed::Halted(_) | Failed::Reach { .. } | Failed::Said(_)) => {
            Err(OpenError::OpenerFailed(target.to_path_buf()))
        }
    }
}

#[cfg(target_os = "macos")]
fn start_app(bundle: &Path, window: Window) -> Result<(), OpenError> {
    let waiter = std::env::current_exe().ok().and_then(|exe| {
        let name = exe.file_name()?.to_os_string();
        Some(Target(bundle).waiter_command(window, std::process::id(), &name))
    });
    let Some(mut waiter) = waiter else {
        return run_opener(Target(bundle).app_command(window), bundle, OPEN_LIMIT);
    };
    waiter
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut waiter, 0);
    match waiter.spawn() {
        Ok(_) => Ok(()),
        Err(_) => run_opener(Target(bundle).app_command(window), bundle, OPEN_LIMIT),
    }
}

#[cfg(not(target_os = "macos"))]
fn start_app(bundle: &Path, window: Window) -> Result<(), OpenError> {
    let mut command = Target(bundle).app_command(window);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
        .spawn()
        .map(|_| ())
        .map_err(OpenError::OpenerNotStarted)
}

fn run(what: &str, target: &Path) -> Result<(), OpenError> {
    if let Some(done) = logged(&json!({"what": what, "path": target})) {
        return done;
    }
    run_opener(system(what == "reveal", target), target, OPEN_LIMIT)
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
fn system(reveal: bool, target: &Path) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(target.parent().filter(|_| reveal).unwrap_or(target));
    command
}

#[cfg(test)]
#[path = "tests/open.rs"]
mod tests;
