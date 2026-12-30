use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::Context;
use prw_answers::uninstall::AppFate;
use prw_backend::installpress::InstallPress;
use prw_backend::AppRuntime;
use prw_core::log::{Logs, OrLog, DASHBOARD};
use prw_core::open::Target;
use prw_core::process;
use prw_core::OpenError;
use prw_errors::Report;
use prw_types::statedir::StateDir;
use prw_types::window::Window;
use prw_window::around::{Around, Knocking};
use prw_window::heard::Heard;
use prw_window::loginitem::AskedStore;
use prw_window::presence::Knock;
use prw_window::systemerror::SystemError;

struct FileAsked(PathBuf);

impl AskedStore for FileAsked {
    fn exists(&self) -> bool {
        self.0.exists()
    }

    fn mark(&self) {
        if let Some(folder) = self.0.parent() {
            std::fs::create_dir_all(folder).or_log("login item asked folder");
        }
        std::fs::write(&self.0, "").or_log("login item asked marker");
    }

    fn clear(&self) {
        match std::fs::remove_file(&self.0) {
            Ok(()) => {}
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => {
                tracing::debug!(
                    path = %self.0.display(),
                    %why,
                    "could not remove login item asked marker"
                );
            }
        }
    }
}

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
            Logs::new(&state_dir).line(DASHBOARD, &format!("Quit: app stopped ({reason})"));
            process::beside_the_check(|| then(&state_dir));
            if let Err(why) = done.send("app stopped".into()) {
                tracing::debug!(%why, "stop_then: receiver dropped before app stopped signal");
            }
        });
        said
    }

    pub fn relaunch_failed(state_dir: &StateDir, why: &OpenError) {
        let said = format!("relaunch failed: {why}");
        Logs::new(state_dir).line(DASHBOARD, &said);
        if Report::new("app", "error", &said).send(state_dir).is_none() {
            tracing::debug!("could not send relaunch failure report");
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
            if let Err(why) = Target(&bundle).app(mode, state_dir) {
                Self::relaunch_failed(state_dir, &why);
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
        Logs::new(&self.state_dir).line(DASHBOARD, &format!("{message}: {detail}"));
        let mut error = Report::new("report", "error", message);
        error.detail = Some(detail.to_string()).filter(|detail| !detail.is_empty());
        error.reporter = "PR Watch".into();
        if error.send(&self.state_dir).is_none() {
            tracing::debug!("could not send app report");
        }
    }

    fn uninstalled(&self) {
        self.runtime.cancel.cancel();
    }

    fn app_after_uninstall(&self) -> AppFate {
        InstallPress::app_after_uninstall(&self.state_dir)
    }

    fn trash_app(&self) -> Result<(), SystemError> {
        #[cfg(target_os = "macos")]
        {
            let bundle = self.bundle.as_deref().ok_or(SystemError::NotAnApp)?;
            prw_window::trash::Trash::put(bundle)
        }
        #[cfg(not(target_os = "macos"))]
        Ok(())
    }

    fn wait_exit(&self, done: Option<Receiver<String>>, reason: &str) {
        let receiver = done.unwrap_or_else(|| self.stop_everything(reason));
        if let Err(why) = receiver.recv() {
            tracing::debug!(%why, "wait_exit: stop sender dropped before reply");
        }
    }

    fn watch_swap(&self, program: PathBuf, every: Duration, wake: Context) -> Receiver<()> {
        crate::swap::Swap::watch(program, every, wake)
    }

    fn forward_knock(&self, from: Knocking, knocks: SyncSender<Knock>, ctx: Context) {
        std::thread::spawn(move || {
            for knock in from {
                if matches!(knocks.try_send(knock), Err(TrySendError::Disconnected(_))) {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }

    #[cfg(target_os = "macos")]
    fn setup_notices(&self, heard: SyncSender<Heard>, ctx: Context, allow: bool) {
        crate::notifier::Notifier::listen(heard, ctx);
        if allow {
            crate::notifier::Notifier::allow();
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn setup_notices(&self, _heard: SyncSender<Heard>, _ctx: Context, _allow: bool) {}

    fn login_asked(&self, path: PathBuf) -> Box<dyn AskedStore> {
        Box::new(FileAsked(path))
    }
}

#[cfg(test)]
#[path = "tests/appshell.rs"]
mod tests;
