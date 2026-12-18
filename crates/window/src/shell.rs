use crate::around::Around;
use crate::heard::Heard;
use crate::loginitem::{Login, LoginFailed, LoginGo};
use crate::quit::Quit;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError};

#[derive(Debug, PartialEq, Eq)]
pub enum Told {
    Heard(Heard),
    Exit,
}

pub struct Shell {
    around: Box<dyn Around>,
    login: Login,
    quit: Quit,
    swapped: Receiver<()>,
    heard: Receiver<Heard>,
    heard_to: SyncSender<Heard>,
    starting: Option<Receiver<Result<(), LoginFailed>>>,
    failed: Option<LoginFailed>,
    uninstalled: bool,
}

impl Shell {
    pub fn new(around: Box<dyn Around>, login: Login, swapped: Receiver<()>) -> Self {
        let (heard_to, heard) = sync_channel(64);
        Shell {
            around,
            login,
            quit: Quit::default(),
            swapped,
            heard,
            heard_to,
            starting: None,
            failed: None,
            uninstalled: false,
        }
    }

    pub fn setup_notices_through(&self, ctx: &eframe::egui::Context, allow: bool) {
        self.around
            .setup_notices(self.heard_to(), ctx.clone(), allow);
    }

    pub fn heard_to(&self) -> SyncSender<Heard> {
        self.heard_to.clone()
    }

    pub fn start(&mut self) {
        self.starting = Some(self.login.once_by_default_bg());
    }

    pub fn login_is_on(&mut self, now: f64) -> Option<bool> {
        self.login.seen_on(now)
    }

    pub fn toggle_login(&mut self) {
        if let Err(failed) = self.login.toggle() {
            self.keep(&failed);
            self.failed = Some(failed);
        }
    }

    fn keep(&self, failed: &LoginFailed) {
        let (message, detail) = failed.error();
        self.around.report(&message, &detail);
    }

    pub fn failed(&self) -> Option<&LoginFailed> {
        self.failed.as_ref()
    }

    pub fn answered(&mut self, go: LoginGo) {
        if go == LoginGo::OpenSettings {
            self.login.item.open_settings();
        }
        self.failed = None;
    }

    pub fn quit(&mut self, now: f64, reason: &str) {
        self.quit.begin(&*self.around, now, reason);
    }

    pub fn leave_alone(&mut self) {
        self.quit.leave_alone();
    }

    pub fn is_stopping(&self) -> bool {
        self.quit.is_stopping()
    }

    pub fn uninstalled(&mut self) {
        self.login.forget_bg();
        self.around.uninstalled();
        self.uninstalled = true;
        self.quit.leave_alone();
    }

    pub fn is_uninstalled(&self) -> bool {
        self.uninstalled
    }

    pub fn swapped(&mut self, shown: bool) -> bool {
        if self.swapped.try_recv().is_ok() {
            self.quit.leave(&*self.around, shown, "update swap");
        }
        self.quit.left()
    }

    pub fn switch_to(&mut self, bundle: &std::path::Path, shown: bool, reason: &str) {
        self.quit.leave_to(&*self.around, bundle, shown, reason);
    }

    pub fn is_leaving(&self) -> bool {
        self.quit.is_leaving()
    }

    pub fn poll(&mut self, now: f64) -> Vec<Told> {
        if let Some(rx) = &self.starting {
            match rx.try_recv() {
                Ok(Err(failed)) => {
                    self.keep(&failed);
                    self.starting = None;
                }
                Ok(Ok(())) | Err(TryRecvError::Disconnected) => self.starting = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let mut told: Vec<Told> = self.heard.try_iter().map(Told::Heard).collect();
        if self.quit.is_stopping() && self.quit.finished(now) {
            told.push(Told::Exit);
        }
        told
    }

    pub fn on_exit(&mut self) {
        self.quit.on_exit(&*self.around);
        if self.uninstalled {
            if let Err(why) = self.around.trash_app() {
                self.around.report(
                    &format!(
                        "Drag PR Watch to the Trash. Everything else of it is removed; the app could not move itself ({why})."
                    ),
                    "",
                );
            }
        }
    }
}
