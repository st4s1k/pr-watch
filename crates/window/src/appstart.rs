// How the PR Watch app starts around its window (`prw window --app`): the refusal that stops it, whether the window opens at all, the
// login item, the watch for an update's swap, and the notifications' clicks. `prw` gives what it owns (`Around`, the state folder,
// the program); this makes the `Shell` of it and sets the app up.
use crate::app::App;
use crate::around::Around;
use crate::loginitem::Login;
use crate::refusal::Refusal;
use crate::shell::Shell;
use crate::swap::{Swap, EVERY};
use crate::wake::Wake;
use eframe::egui::Context;
use std::path::PathBuf;
use std::sync::mpsc::channel;

pub struct AppStart {
    pub around: Box<dyn Around>,
    /// Why the app must not start, when it must not.
    pub refusal: Option<Refusal>,
    /// An update's swap or a crash opened the app again: `Some(true)` when its window was open then.
    pub relaunched: Option<bool>,
    /// The state folder: the mark of the login item is kept in it.
    pub state_dir: PathBuf,
    /// The app's own program, which an update swaps.
    pub program: PathBuf,
    /// This is a git checkout's app: it sends no notifications, opens at login only when asked and is never swapped.
    pub checkout: bool,
}

impl AppStart {
    /// Whether the window opens hidden: an update's relaunch of a hidden window, or the person logging in.
    fn hidden(&self, login_launch: bool) -> bool {
        match self.relaunched {
            Some(shown) => !shown,
            None => login_launch,
        }
    }

    /// Sets `app` up as the PR Watch app. Run while the app starts, on the main thread.
    pub fn apply(self, app: App, ctx: &Context, wake: Wake) -> App {
        if let Some(refusal) = self.refusal {
            return app.with_refusal(refusal);
        }
        #[cfg(target_os = "macos")]
        let login_launch = crate::loginlaunch::LoginLaunch::detect();
        #[cfg(not(target_os = "macos"))]
        let login_launch = false;
        let hidden = self.hidden(login_launch);
        let swapped = if self.checkout {
            channel().1
        } else {
            Swap::watch(self.program, EVERY, ctx.clone())
        };
        #[cfg(target_os = "macos")]
        let item = Box::new(crate::smlogin::SmLogin);
        #[cfg(not(target_os = "macos"))]
        let item = Box::new(crate::loginitem::NoLogin);
        let login = Login::new(item, self.state_dir.join("login-asked")).with_wake(wake);
        let shell = Shell::new(self.around, login, swapped);
        #[cfg(target_os = "macos")]
        {
            // before the app's start ends: a click on a notification may be what started it
            crate::notifier::Notifier::listen(shell.heard_to(), ctx.clone());
            if !self.checkout {
                crate::notifier::Notifier::allow();
            }
        }
        if !self.checkout {
            shell.start();
        }
        let app = app.with_shell(shell);
        if hidden {
            app.start_hidden()
        } else {
            app
        }
    }
}
