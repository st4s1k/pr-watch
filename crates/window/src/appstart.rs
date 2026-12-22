use crate::app::App;
use crate::around::Around;
use crate::loginitem::Login;
use crate::presence::Knock;
use crate::refusal::Refusal;
use crate::shell::Shell;
use crate::wake::Wake;
use eframe::egui::Context;
use prw_types::leave::Leave;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender};
use std::time::Duration;

const SWAP_EVERY: Duration = Duration::from_secs(2);

pub struct AppStart {
    pub around: Box<dyn Around>,
    pub refusal: Option<Refusal>,
    pub relaunched: Option<bool>,
    pub state_dir: PathBuf,
    pub program: PathBuf,
    pub checkout: bool,
    pub show_window: Option<Receiver<()>>,
    pub quit_window: Option<Receiver<Leave>>,
}

impl AppStart {
    fn hidden(&self, login_launch: bool) -> bool {
        match self.relaunched {
            Some(shown) => !shown,
            None => login_launch,
        }
    }

    fn forward_knocks(&mut self, knocks: &SyncSender<Knock>, ctx: &Context) {
        if let Some(rx) = self.show_window.take() {
            let reopen = rx.into_iter().map(|()| Knock::Reopen);
            self.around
                .forward_knock(Box::new(reopen), knocks.clone(), ctx.clone());
        }
        if let Some(rx) = self.quit_window.take() {
            let leave = rx.into_iter().map(Knock::from);
            self.around
                .forward_knock(Box::new(leave), knocks.clone(), ctx.clone());
        }
    }

    pub fn apply(mut self, app: App, ctx: &Context, wake: Wake) -> App {
        self.forward_knocks(&app.knocks(), ctx);
        if let Some(refusal) = self.refusal {
            return app.with_refusal(refusal);
        }
        #[cfg(target_os = "macos")]
        let login_launch = crate::loginlaunch::LoginLaunch::detect();
        #[cfg(not(target_os = "macos"))]
        let login_launch = false;
        let hidden = self.hidden(login_launch);
        let swapped = if self.checkout {
            crate::prw::never()
        } else {
            self.around
                .watch_swap(self.program, SWAP_EVERY, ctx.clone())
        };
        #[cfg(target_os = "macos")]
        let item = Box::new(crate::smlogin::SmLogin);
        #[cfg(not(target_os = "macos"))]
        let item = Box::new(crate::loginitem::NoLogin);
        let asked = self.around.login_asked(self.state_dir.join("login-asked"));
        let login = Login::new(item, asked).with_wake(wake);
        let mut shell = Shell::new(self.around, login, swapped);
        #[cfg(target_os = "macos")]
        shell.setup_notices_through(ctx, !self.checkout);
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
