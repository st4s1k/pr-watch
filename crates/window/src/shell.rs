// The app around the window (`prw window --app`): what the PR Watch app does besides drawing. Its Quit stops everything first; an
// update's swap makes it leave and the dashboard open the new one; it opens at login once by default; a click on a notification
// reaches it; an uninstall makes it move itself to the Trash. The window draws and asks; this keeps the state of each and says
// what the window is to do (`Told`). The outside world is `Around` (`prw`'s) and `LoginItem` (the system's), so a test hands fakes.
use crate::around::Around;
use crate::heard::Heard;
use crate::loginitem::{Login, LoginFailed, LoginGo};
use crate::quit::Quit;
use std::sync::mpsc::{channel, Receiver, Sender};

/// What the window is to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Told {
    /// The system told the app something from outside.
    Heard(Heard),
    /// The app ends now: the stop is done, or none is wanted.
    Exit,
}

pub struct Shell {
    around: Box<dyn Around>,
    login: Login,
    quit: Quit,
    /// An update swapped the app on disk.
    swapped: Receiver<()>,
    heard: Receiver<Heard>,
    heard_to: Sender<Heard>,
    /// Open at Login could not be turned on or off, and the question says so.
    failed: Option<LoginFailed>,
    /// An uninstall ran: the app moves itself to the Trash as it ends.
    uninstalled: bool,
}

impl Shell {
    pub fn new(around: Box<dyn Around>, login: Login, swapped: Receiver<()>) -> Self {
        let (heard_to, heard) = channel();
        Shell {
            around,
            login,
            quit: Quit::default(),
            swapped,
            heard,
            heard_to,
            failed: None,
            uninstalled: false,
        }
    }

    /// Where the system's clicks on a notification are sent.
    pub fn heard_to(&self) -> Sender<Heard> {
        self.heard_to.clone()
    }

    /// The app's start: it opens at login, once by default. A refusal goes to Errors, not in the person's face.
    pub fn start(&self) {
        if let Err(failed) = self.login.once_by_default() {
            self.keep(&failed);
        }
    }

    pub fn login_is_on(&mut self, now: f64) -> Option<bool> {
        self.login.seen_on(now)
    }

    /// The menu's Open at Login: a refusal goes to Errors and a question says it at once.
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

    /// The question that says Open at Login failed, while it stands.
    pub fn failed(&self) -> Option<&LoginFailed> {
        self.failed.as_ref()
    }

    /// The answer to that question.
    pub fn answered(&mut self, go: LoginGo) {
        if go == LoginGo::OpenSettings {
            self.login.item.open_settings();
        }
        self.failed = None;
    }

    /// Quit: everything of PR Watch stops, then the app ends (`poll` says when).
    pub fn quit(&mut self, now: f64) {
        self.quit.begin(&*self.around, now);
    }

    pub fn is_stopping(&self) -> bool {
        self.quit.is_stopping()
    }

    /// An uninstall ran (its answer came back ok): the login item and its mark go, and the dashboard is not started again. The
    /// window stays to show what was removed; the app ends, moving itself to the Trash, when it is closed or quit.
    pub fn uninstalled(&mut self) {
        self.login.forget();
        self.around.uninstalled();
        self.uninstalled = true;
        self.quit.leave_alone();
    }

    /// An uninstall ran: any way out now ends the app.
    pub fn is_uninstalled(&self) -> bool {
        self.uninstalled
    }

    /// What has come since the last call. `shown`: the window is on the screen.
    pub fn poll(&mut self, now: f64, shown: bool) -> Vec<Told> {
        let mut told: Vec<Told> = self.heard.try_iter().map(Told::Heard).collect();
        if self.swapped.try_recv().is_ok() {
            self.around.leaving(shown);
            self.quit.leave_alone();
            told.push(Told::Exit);
        }
        if self.quit.is_stopping() && self.quit.finished(now) {
            told.push(Told::Exit);
        }
        told
    }

    /// The app is ending, whichever way: what is not stopped stops, and an uninstalled app goes to the Trash.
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
