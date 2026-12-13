use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use prw_backend::AppRuntime;
use prw_core::open::Target;
use prw_errors::Report;
use prw_types::statedir::StateDir;
use prw_types::window::Window;
use prw_window::around::Around;
use prw_window::systemerror::SystemError;

pub struct AppAround {
    state_dir: StateDir,
    bundle: Option<PathBuf>,
    tokio: Arc<tokio::runtime::Runtime>,
    runtime: Arc<AppRuntime>,
}

impl AppAround {
    pub fn new(
        state_dir: StateDir,
        program: &Path,
        app: Option<&Path>,
        tokio: Arc<tokio::runtime::Runtime>,
        runtime: Arc<AppRuntime>,
    ) -> AppAround {
        let bundle = app
            .map(Path::to_path_buf)
            .or_else(|| Self::bundle_of(program));
        AppAround {
            state_dir,
            bundle,
            tokio,
            runtime,
        }
    }

    pub fn bundle_of(program: &Path) -> Option<PathBuf> {
        program
            .ancestors()
            .find(|up| up.extension().is_some_and(|ext| ext == "app"))
            .map(Path::to_path_buf)
    }

    fn log(&self, text: &str) {
        let log = self.state_dir.log("dashboard");
        if let Some(folder) = log.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(file, "{text}");
        }
    }
}

impl Around for AppAround {
    fn stop_everything(&self, reason: &str) -> Receiver<String> {
        let (done, said) = channel();
        let tokio = Arc::clone(&self.tokio);
        let runtime = Arc::clone(&self.runtime);
        let state_dir = self.state_dir.clone();
        let reason = reason.to_string();
        std::thread::spawn(move || {
            tokio.block_on(runtime.shutdown(&reason));
            let log = state_dir.log("dashboard");
            if let Some(folder) = log.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
                let _ = writeln!(file, "Quit: app stopped ({reason})");
            }
            let _ = done.send("app stopped".into());
        });
        said
    }

    fn leaving(&self, shown: bool, reason: &str) {
        self.tokio.block_on(self.runtime.shutdown(reason));
        self.log(&format!("Quit: app stopped ({reason})"));
        let Some(bundle) = self.bundle.as_deref() else {
            return;
        };
        let mode = if shown { Window::Shown } else { Window::Hidden };
        if let Err(why) = Target(bundle).app(mode) {
            self.log(&format!("relaunch failed: {why}"));
        }
    }

    fn report(&self, message: &str, detail: &str) {
        self.log(&format!("{message}: {detail}"));
        let mut error = Report::new("report", "error", message);
        error.detail = Some(detail.to_string()).filter(|detail| !detail.is_empty());
        error.reporter = "PR Watch".into();
        let _ = error.send(&self.state_dir);
    }

    fn uninstalled(&self) {
        self.runtime.cancel.cancel();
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
