use crate::systemerror::SystemError;
use crate::wake::Wake;
use eframe::egui::{Context, Id, Modal, RichText};
use prw_core::log::OrLog;
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginState {
    On,
    Off,
    NeedsApproval,
}

pub trait LoginItem: Send + Sync {
    fn state(&self) -> LoginState;
    fn register(&self) -> Result<(), SystemError>;
    fn unregister(&self) -> Result<(), SystemError>;
    fn open_settings(&self);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginFailed {
    pub way: &'static str,
    pub detail: String,
}

impl LoginFailed {
    pub fn words(&self) -> (String, String) {
        (
            format!("Open at Login could not be turned {}", self.way),
            self.hint(),
        )
    }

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

pub const LOOK_EVERY: f64 = 2.0;

pub struct Login {
    pub item: Arc<dyn LoginItem>,
    asked: PathBuf,
    wake: Wake,
    on: Option<bool>,
    looked: Option<f64>,
    looking: Option<Receiver<bool>>,
}

impl Login {
    pub fn new(item: Box<dyn LoginItem>, asked: PathBuf) -> Self {
        Login {
            item: item.into(),
            asked,
            wake: Wake::default(),
            on: None,
            looked: None,
            looking: None,
        }
    }

    #[must_use]
    pub fn with_wake(mut self, wake: Wake) -> Self {
        self.wake = wake;
        self
    }

    pub fn seen_on(&mut self, now: f64) -> Option<bool> {
        if let Some(receiver) = &self.looking {
            match receiver.try_recv() {
                Ok(on) => {
                    self.on = Some(on);
                    self.looking = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.looking = None,
            }
        }
        if self.looking.is_none() && self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            let item = Arc::clone(&self.item);
            self.looking = Some(self.wake.on_thread(move || item.state() == LoginState::On));
        }
        self.on
    }

    pub fn once_by_default(&self) -> Result<(), LoginFailed> {
        if self.asked.exists() {
            return Ok(());
        }
        if let Some(folder) = self.asked.parent() {
            std::fs::create_dir_all(folder).or_log("login item folder");
        }
        std::fs::write(&self.asked, "").or_log("login item marker");
        self.turn(true)
    }

    pub fn toggle(&mut self) -> Result<(), LoginFailed> {
        let on = !self
            .on
            .unwrap_or_else(|| self.item.state() == LoginState::On);
        self.looking = None;
        self.looked = None;
        let turned = self.turn(on);
        if turned.is_ok() {
            self.on = Some(on);
        }
        turned
    }

    pub fn forget(&mut self) {
        self.on = Some(false);
        self.looking = None;
        self.looked = None;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginGo {
    OpenSettings,
    Dismiss,
}

impl LoginFailed {
    pub fn show(&self, ctx: &Context) -> Option<LoginGo> {
        let (title, text) = self.words();
        let modal = Modal::new(Id::unique("prw-login-failed")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(theme::ASK_WIDTH);
            ui.label(RichText::new(title).font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(text).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            let foot = Foot {
                cancel: Some(Press::boxed("Got it")),
                presses: &[Press::main("Open Login Items")],
                first: false,
            };
            match foot.show(ui) {
                Pressed::Press(_) => Some(LoginGo::OpenSettings),
                Pressed::Cancel => Some(LoginGo::Dismiss),
                Pressed::Waiting => None,
            }
        });
        match modal.inner {
            None if modal.should_close() => Some(LoginGo::Dismiss),
            go => go,
        }
    }
}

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
