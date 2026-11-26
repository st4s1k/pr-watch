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
    pub refusal: Option<Refusal>,
    pub relaunched: Option<bool>,
    pub state_dir: PathBuf,
    pub program: PathBuf,
    pub checkout: bool,
}

impl AppStart {
    fn hidden(&self, login_launch: bool) -> bool {
        match self.relaunched {
            Some(shown) => !shown,
            None => login_launch,
        }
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
