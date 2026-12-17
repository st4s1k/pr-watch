use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver};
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

    fn stop_then(
        &self,
        reason: &str,
        then: impl FnOnce(&StateDir) + Send + 'static,
    ) -> Receiver<String> {
        let (done, said) = sync_channel(1);
        let tokio = Arc::clone(&self.tokio);
        let runtime = Arc::clone(&self.runtime);
        let state_dir = self.state_dir.clone();
        let reason = reason.to_string();
        std::thread::spawn(move || {
            tokio.block_on(runtime.shutdown(&reason));
            Self::log(&state_dir, &format!("Quit: app stopped ({reason})"));
            then(&state_dir);
            let _ = done.send("app stopped".into());
        });
        said
    }

    fn log(state_dir: &StateDir, text: &str) {
        let log = state_dir.log("dashboard");
        if let Some(folder) = log.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(file, "{text}");
        }
    }
}

impl AppAround {
    fn leave_bundle(&self, bundle: Option<PathBuf>, shown: bool, reason: &str) -> Receiver<String> {
        self.stop_then(reason, move |state_dir| {
            let Some(bundle) = bundle else {
                return;
            };
            let mode = if shown { Window::Shown } else { Window::Hidden };
            if let Err(why) = Target(&bundle).app(mode) {
                Self::log(state_dir, &format!("relaunch failed: {why}"));
            }
        })
    }
}

impl Around for AppAround {
    fn stop_everything(&self, reason: &str) -> Receiver<String> {
        self.stop_then(reason, |_| {})
    }

    fn leaving(&self, shown: bool, reason: &str) -> Receiver<String> {
        self.leave_bundle(self.bundle.clone(), shown, reason)
    }

    fn leaving_to(&self, bundle: &Path, shown: bool, reason: &str) -> Receiver<String> {
        self.leave_bundle(Some(bundle.to_path_buf()), shown, reason)
    }

    fn report(&self, message: &str, detail: &str) {
        Self::log(&self.state_dir, &format!("{message}: {detail}"));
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
