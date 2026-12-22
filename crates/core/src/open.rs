use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use crate::process::{self, Failed};
use crate::OpenError;
use prw_types::statedir::StateDir;
use prw_types::window::Window;
use prw_types::System;

const OPEN_LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenAs {
    SameApp,
    NewInstance,
}

pub struct Target<'a>(pub &'a Path);

impl Target<'_> {
    pub fn open(&self) -> Result<(), OpenError> {
        run(Ask::Open, self.0)
    }

    pub fn reveal(&self) -> Result<(), OpenError> {
        run(Ask::Reveal, self.0)
    }

    pub fn app(&self, window: Window, state_dir: &StateDir) -> Result<(), OpenError> {
        let bundle = self.0;
        if let Some(done) = logged(&json!({"what": "app", "path": bundle, "window": window.word()}))
        {
            return done;
        }
        start_app(bundle, window, state_dir)
    }

    pub fn bundle_app_command(&self, window: Window, open_as: OpenAs, state_dir: &Path) -> Command {
        let mut command = Command::new("open");
        command.arg("-g");
        if open_as == OpenAs::NewInstance {
            command.arg("-n");
        }
        command
            .arg(self.0)
            .args(["--args", "--relaunched", window.word()])
            .env("PRW_STATE_DIR", state_dir);
        command
    }

    pub fn waiter_command(
        &self,
        window: Window,
        old_pid: u32,
        state_dir: &StateDir,
        exe_name: &std::ffi::OsStr,
    ) -> Command {
        let mut command = Command::new(self.0.join("Contents/MacOS").join(exe_name));
        command
            .args(["window", "--after-pid", &old_pid.to_string()])
            .args(["--relaunched", window.word()])
            .arg("--state-dir")
            .arg(&**state_dir);
        command
    }

    pub fn relaunch(
        &self,
        window: Window,
        open_as: OpenAs,
        state_dir: &StateDir,
    ) -> Result<(), OpenError> {
        let state_dir = std::path::absolute(&**state_dir).map_err(|why| OpenError::Io {
            step: "the full path of the state folder is not known",
            why,
        })?;
        let command = self.bundle_app_command(window, open_as, &state_dir);
        run_opener(command, self.0, OPEN_LIMIT)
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

fn run_opener(command: Command, target: &Path, limit: Duration) -> Result<(), OpenError> {
    process::run_quiet(command, "open", limit).map_err(|why| refused(&why, target))
}

fn refused(why: &Failed, target: &Path) -> OpenError {
    match why {
        Failed::TimedOut => OpenError::TimedOut(target.to_path_buf()),
        Failed::Halted(_) | Failed::Reach { .. } | Failed::Said(_) => {
            OpenError::OpenerFailed(target.to_path_buf())
        }
    }
}

#[cfg(target_os = "macos")]
fn start_app(bundle: &Path, window: Window, state_dir: &StateDir) -> Result<(), OpenError> {
    let waiter = std::env::current_exe().ok().and_then(|exe| {
        let name = exe.file_name()?.to_os_string();
        Some(Target(bundle).waiter_command(window, std::process::id(), state_dir, &name))
    });
    let Some(mut waiter) = waiter else {
        return Target(bundle).relaunch(window, OpenAs::SameApp, state_dir);
    };
    waiter
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut waiter, 0);
    match waiter.spawn() {
        Ok(_) => Ok(()),
        Err(_) => Target(bundle).relaunch(window, OpenAs::SameApp, state_dir),
    }
}

#[cfg(not(target_os = "macos"))]
fn start_app(bundle: &Path, window: Window, _state_dir: &StateDir) -> Result<(), OpenError> {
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

fn run(ask: Ask, target: &Path) -> Result<(), OpenError> {
    if let Some(done) = logged(&json!({"what": ask.word(), "path": target})) {
        return done;
    }
    Opener::of(System::current(), ask, target)?.run(target)
}

#[derive(Clone, Copy)]
enum Ask {
    Open,
    Reveal,
}

impl Ask {
    fn word(self) -> &'static str {
        match self {
            Ask::Open => "open",
            Ask::Reveal => "reveal",
        }
    }
}

enum Arg {
    Plain(OsString),
    Quoted(OsString),
}

struct Opener {
    program: &'static str,
    args: Vec<Arg>,
    exit_counts: bool,
}

impl Opener {
    fn of(system: System, ask: Ask, target: &Path) -> Result<Opener, OpenError> {
        let plain = |path: &Path| Arg::Plain(path.into());
        let (program, args) = match (system, ask) {
            (System::Mac, Ask::Open) => ("open", vec![plain(target)]),
            (System::Mac, Ask::Reveal) => ("open", vec![Arg::Plain("-R".into()), plain(target)]),
            (System::Linux, Ask::Open) => ("xdg-open", vec![plain(target)]),
            (System::Linux, Ask::Reveal) => {
                ("xdg-open", vec![plain(target.parent().unwrap_or(target))])
            }
            (System::Windows, _) => {
                let select = match ask {
                    Ask::Open => "",
                    Ask::Reveal => "/select,",
                };
                let path = target.to_string_lossy().replace('/', "\\");
                if path.contains('"') {
                    return Err(OpenError::OpenerFailed(target.to_path_buf()));
                }
                let quoted = format!("{select}\"{path}\"");
                ("explorer.exe", vec![Arg::Quoted(quoted.into())])
            }
        };
        Ok(Opener {
            program,
            args,
            exit_counts: system != System::Windows,
        })
    }

    fn command(&self) -> Command {
        let mut command = Command::new(self.program);
        for arg in &self.args {
            match arg {
                Arg::Plain(text) => command.arg(text),
                #[cfg(windows)]
                Arg::Quoted(text) => {
                    std::os::windows::process::CommandExt::raw_arg(&mut command, text)
                }
                #[cfg(not(windows))]
                Arg::Quoted(text) => command.arg(text),
            };
        }
        command
    }

    fn run(&self, target: &Path) -> Result<(), OpenError> {
        if !self.exit_counts && !target.exists() {
            return Err(OpenError::OpenerFailed(target.to_path_buf()));
        }
        match process::run_quiet(self.command(), "open", OPEN_LIMIT) {
            Err(Failed::Said(_)) if !self.exit_counts => Ok(()),
            done => done.map_err(|why| refused(&why, target)),
        }
    }
}

#[cfg(test)]
#[path = "tests/open.rs"]
mod tests;
