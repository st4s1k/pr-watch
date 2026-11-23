//! The PR Watch app's side that is `prw`'s (`prw window --app`): the dashboard it starts and keeps (`prw serve --app`, found again
//! or started again when it is gone), the app stream it holds so serve knows an app is there, `prw reopen` at its start, and what
//! Quit, an update's swap and an uninstall ask of it. The window asks through `Around`; nothing here draws.
#![allow(clippy::disallowed_methods)] // the app owns the dashboard's child process
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::action::LoopButton;
use prw_core::here::Here;
use prw_core::statedir::StateDir;
use prw_errors::Report;
use prw_serve::Serve;
use prw_window::around::Around;
use prw_window::systemerror::SystemError;
use serde_json::json;

/// How long a start of the dashboard is left before it is tried again.
const RETRY: Duration = Duration::from_secs(5);
/// How long `leaving` waits for serve's answer.
const LEAVING: Duration = Duration::from_secs(2);

/// What the backend thread and the window's calls share.
struct Shared {
    state_dir: StateDir,
    /// `bin/prw` of this copy.
    program: PathBuf,
    /// The folder the dashboard runs in: this copy's.
    home: PathBuf,
    /// The dashboard this app started, while it runs.
    serve: Mutex<Option<Child>>,
    /// Quit or an uninstall began: the dashboard is not started again.
    stopping: AtomicBool,
}

pub struct AppAround {
    shared: Arc<Shared>,
    /// The `*.app` this copy is, for the last step of an uninstall.
    bundle: Option<PathBuf>,
}

impl AppAround {
    /// The app of `here`, over `state_dir`. Nothing runs until `begin`.
    pub fn new(state_dir: StateDir, here: &Here) -> AppAround {
        let shared = Arc::new(Shared {
            state_dir,
            program: here.dir.join("bin/prw"),
            home: here.dir.clone(),
            serve: Mutex::new(None),
            stopping: AtomicBool::new(false),
        });
        AppAround {
            shared,
            bundle: here.app.clone(),
        }
    }

    /// Starts keeping the dashboard on a thread of its own, after `prw reopen` unless an update's relaunch opened the app (the
    /// watcher was never stopped then).
    pub fn begin(&self, relaunched: bool) {
        let kept = self.shared.clone();
        std::thread::spawn(move || kept.keep(!relaunched));
    }

    /// The PATH the dashboard runs with: a Finder launch has a bare one, and gh and claude live in Homebrew's folders or in
    /// `~/.local/bin`.
    fn path(user: &Path, now: Option<&str>) -> String {
        let more = [
            user.join(".local/bin").display().to_string(),
            "/opt/homebrew/bin".into(),
            "/usr/local/bin".into(),
        ];
        let now = now.unwrap_or("/usr/bin:/bin:/usr/sbin:/sbin");
        format!("{}:{now}", more.join(":"))
    }
}

impl Shared {
    /// Writes a line to the dashboard's log.
    fn log(&self, text: &str) {
        let log = self.state_dir.log("dashboard");
        if let Some(folder) = log.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(file, "{text}");
        }
    }

    /// The app's life: the watcher a Quit turned off goes on again, then the dashboard is kept for as long as the app runs.
    fn keep(&self, reopen: bool) {
        if reopen {
            if let Err(failure) = Serve::of(&self.state_dir).press(LoopButton::Reopen, false) {
                self.log(&format!("reopen: {}", failure.line));
            }
        }
        let mut tried: Option<Instant> = None;
        while !self.stopping.load(Ordering::SeqCst) {
            if Serve::of(&self.state_dir).hold_app().is_ok() {
                std::thread::sleep(Duration::from_secs(1)); // it ended: look again
                continue;
            }
            if tried.is_none_or(|at| at.elapsed() >= RETRY) {
                tried = Some(Instant::now());
                self.start_serve();
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    /// Starts `prw serve --app`, or finds the one that runs (it says its address and ends). Its output goes to the log.
    fn start_serve(&self) {
        let mut running = self.serve.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(child) = running.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                return; // still starting
            }
        }
        let user = prw_core::computer::Computer::user_dir().unwrap_or_default();
        let log = self.state_dir.log("dashboard");
        if let Some(folder) = log.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let out = |file: std::fs::File| Stdio::from(file);
        let Ok(file) = OpenOptions::new().create(true).append(true).open(&log) else {
            return;
        };
        let Ok(more) = file.try_clone() else {
            return;
        };
        let started = Command::new(&self.program)
            .args(["serve", "--app"])
            .env(
                "PATH",
                AppAround::path(&user, std::env::var("PATH").ok().as_deref()),
            )
            .current_dir(&self.home)
            .stdin(Stdio::null())
            .stdout(out(file))
            .stderr(out(more))
            .spawn();
        match started {
            Ok(child) => *running = Some(child),
            Err(why) => self.log(&format!("the dashboard did not start: {why}")),
        }
    }
}

impl Around for AppAround {
    fn stop_everything(&self) -> Receiver<String> {
        let shared = self.shared.clone();
        shared.stopping.store(true, Ordering::SeqCst);
        let (done, said) = channel();
        std::thread::spawn(move || {
            let said = match Serve::of(&shared.state_dir).quit() {
                Ok(text) => text.trim().to_string(),
                Err(failure) => failure.line,
            };
            shared.log(&format!("Quit: {said}"));
            // no config yet: the setup's dashboard did not stop by its own word
            let mut running = shared.serve.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(mut child) = running.take() {
                if child.try_wait().ok().flatten().is_none() {
                    let _ = child.kill();
                }
            }
            let _ = done.send(said);
        });
        said
    }

    fn leaving(&self, shown: bool) {
        let state_dir = self.shared.state_dir.clone();
        let (done, answered) = channel();
        std::thread::spawn(move || {
            let body = json!({
                "pid": std::process::id(),
                "window": if shown { "shown" } else { "hidden" },
            });
            let _ = done.send(Serve::of(&state_dir).post("/api/app/leaving", &body.to_string()));
        });
        let _ = answered.recv_timeout(LEAVING);
    }

    fn report(&self, message: &str, detail: &str) {
        self.shared.log(&format!("{message}: {detail}"));
        let mut error = Report::new("report", "error", message);
        error.detail = Some(detail.to_string()).filter(|detail| !detail.is_empty());
        error.reporter = "PR Watch".into();
        let _ = error.send(&self.shared.state_dir);
    }

    fn uninstalled(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
    }

    fn trash_app(&self) -> Result<(), SystemError> {
        let bundle = self.bundle.as_deref().ok_or(SystemError::NotAnApp)?;
        #[cfg(target_os = "macos")]
        return prw_window::trash::Trash::put(bundle);
        #[cfg(not(target_os = "macos"))]
        Err(SystemError::NoTrash(bundle.display().to_string()))
    }
}

#[cfg(test)]
#[path = "tests/appshell.rs"]
mod tests;
