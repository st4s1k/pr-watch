// Open at login: the app opens when you log in, once by default and by the right-click menu's "Open at Login" after that. The
// Mac's own login item is behind `LoginItem` (`smlogin.rs`), so a test hands it a fake. What was asked once is a mark in a file
// of the state folder; an uninstall takes the item and the mark away, so a reinstall opens at login again.
use crate::systemerror::SystemError;
use eframe::egui::{Context, Id, Modal, RichText};
use prw_ui::theme::{self, semibold};
use std::path::PathBuf;

/// Whether the system opens the app at login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginState {
    On,
    Off,
    /// Registered, but the person has to approve it in System Settings.
    NeedsApproval,
}

/// The system's login item of this app.
pub trait LoginItem {
    fn state(&self) -> LoginState;
    fn register(&self) -> Result<(), SystemError>;
    fn unregister(&self) -> Result<(), SystemError>;
    /// Shows System Settings › General › Login Items.
    fn open_settings(&self);
}

/// Why Open at Login could not be turned on or off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginFailed {
    /// `on` or `off`.
    pub way: &'static str,
    pub detail: String,
}

impl LoginFailed {
    /// What the question over the window says: the title and the line under it.
    pub fn words(&self) -> (String, String) {
        (
            format!("Open at Login could not be turned {}", self.way),
            self.hint(),
        )
    }

    /// What Errors keeps: the message with its hint, and the detail.
    pub fn error(&self) -> (String, String) {
        (
            format!(
                "Open at Login could not be turned {}. {}",
                self.way,
                self.hint()
            ),
            self.detail.clone(),
        )
    }

    fn hint(&self) -> String {
        format!(
            "Turn PR Watch {} in System Settings → General → Login Items.",
            self.way
        )
    }
}

/// The app's Open at Login.
pub struct Login {
    pub item: Box<dyn LoginItem>,
    /// The mark that the default was applied once.
    asked: PathBuf,
}

impl Login {
    pub fn new(item: Box<dyn LoginItem>, asked: PathBuf) -> Self {
        Login { item, asked }
    }

    pub fn is_on(&self) -> bool {
        self.item.state() == LoginState::On
    }

    /// The first start opens the app at login by default, and never again: a person who turned it off keeps it off.
    pub fn once_by_default(&self) -> Result<(), LoginFailed> {
        if self.asked.exists() {
            return Ok(());
        }
        if let Some(folder) = self.asked.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(&self.asked, "");
        self.turn(true)
    }

    /// The menu's Open at Login: on when it is off, off when it is on.
    pub fn toggle(&self) -> Result<(), LoginFailed> {
        self.turn(!self.is_on())
    }

    /// An uninstall ran: the item goes, and so does the mark.
    pub fn forget(&self) {
        let _ = self.item.unregister();
        let _ = std::fs::remove_file(&self.asked);
    }

    fn turn(&self, on: bool) -> Result<(), LoginFailed> {
        let failed = |detail: String| LoginFailed {
            way: if on { "on" } else { "off" },
            detail,
        };
        if !on {
            return self
                .item
                .unregister()
                .map_err(|why| failed(why.to_string()));
        }
        self.item
            .register()
            .map_err(|why| failed(why.to_string()))?;
        if self.item.state() == LoginState::NeedsApproval {
            return Err(failed(
                "it waits for your approval in System Settings".into(),
            ));
        }
        Ok(())
    }
}

/// The answer to the question that says Open at Login could not be turned on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginGo {
    OpenSettings,
    Dismiss,
}

impl LoginFailed {
    /// Draws the question over the window, with the two answers: Open Login Items, and OK.
    pub fn show(&self, ctx: &Context) -> Option<LoginGo> {
        let (title, text) = self.words();
        let modal = Modal::new(Id::unique("prw-login-failed")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(theme::ASK_WIDTH);
            ui.label(RichText::new(title).font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(text).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            let mut go = None;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open Login Items").clicked() {
                    go = Some(LoginGo::OpenSettings);
                }
                if ui.button("OK").clicked() {
                    go = Some(LoginGo::Dismiss);
                }
            });
            go
        });
        match modal.inner {
            None if modal.should_close() => Some(LoginGo::Dismiss),
            go => go,
        }
    }
}

/// Where the system has no login item for the app (not a Mac): it is never on, and cannot be turned on.
#[cfg(not(target_os = "macos"))]
pub struct NoLogin;

#[cfg(not(target_os = "macos"))]
impl LoginItem for NoLogin {
    fn state(&self) -> LoginState {
        LoginState::Off
    }

    fn register(&self) -> Result<(), SystemError> {
        Err(SystemError::Login(
            "this system has no login item for PR Watch yet".into(),
        ))
    }

    fn unregister(&self) -> Result<(), SystemError> {
        Ok(())
    }

    fn open_settings(&self) {}
}
