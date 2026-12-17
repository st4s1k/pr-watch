use crate::app::App;
use crate::around::Around;
use crate::loginitem::Login;
use crate::presence::Knock;
use crate::refusal::Refusal;
use crate::shell::Shell;
use crate::swap::{Swap, EVERY};
use crate::wake::Wake;
use eframe::egui::Context;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};

pub struct AppStart {
    pub around: Box<dyn Around>,
    pub refusal: Option<Refusal>,
    pub relaunched: Option<bool>,
    pub state_dir: PathBuf,
    pub program: PathBuf,
    pub checkout: bool,
    pub show_window: Option<Receiver<()>>,
    pub quit_window: Option<Receiver<()>>,
}

impl AppStart {
    fn hidden(&self, login_launch: bool) -> bool {
        match self.relaunched {
            Some(shown) => !shown,
            None => login_launch,
        }
    }

    fn forward(
        receiver: Option<Receiver<()>>,
        knocks: SyncSender<Knock>,
        knock: Knock,
        ctx: Context,
    ) {
        let Some(receiver) = receiver else {
            return;
        };
        std::thread::spawn(move || {
            while receiver.recv().is_ok() {
                if matches!(knocks.try_send(knock), Err(TrySendError::Disconnected(_))) {
                    break;
                }
                ctx.request_repaint();
            }
        });
    }

    pub fn apply(self, app: App, ctx: &Context, wake: Wake) -> App {
        if let Some(refusal) = self.refusal {
            return app.with_refusal(refusal);
        }
        #[cfg(target_os = "macos")]
        let login_launch = crate::loginlaunch::LoginLaunch::detect();
        #[cfg(not(target_os = "macos"))]
        let login_launch = false;
        let hidden = self.hidden(login_launch);
        let knocks = app.knocks();
        Self::forward(self.show_window, knocks.clone(), Knock::Reopen, ctx.clone());
        Self::forward(
            self.quit_window,
            knocks,
            Knock::Quit("prw quit / api"),
            ctx.clone(),
        );
        let swapped = if self.checkout {
            crate::prw::never()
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
