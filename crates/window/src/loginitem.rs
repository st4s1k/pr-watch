use crate::systemerror::SystemError;
use crate::wake::Wake;
use eframe::egui::{Context, Id, Modal, RichText};
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
use std::sync::atomic::{AtomicBool, Ordering};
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

pub trait AskedStore: Send + Sync {
    fn exists(&self) -> bool;
    fn mark(&self);
    fn clear(&self);
}

#[derive(Default)]
pub struct MemAsked(AtomicBool);

impl AskedStore for MemAsked {
    fn exists(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    fn mark(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn clear(&self) {
        self.0.store(false, Ordering::Relaxed);
    }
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
    asked: Arc<dyn AskedStore>,
    wake: Wake,
    on: Option<bool>,
    looked: Option<f64>,
    looking: Option<Receiver<bool>>,
}

impl Login {
    pub fn new(item: Box<dyn LoginItem>, asked: Box<dyn AskedStore>) -> Self {
        Login {
            item: item.into(),
            asked: Arc::from(asked),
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
        Self::once_in(&*self.item, &*self.asked)
    }

    pub(crate) fn once_by_default_bg(&self) -> Receiver<Result<(), LoginFailed>> {
        let item = Arc::clone(&self.item);
        let asked = Arc::clone(&self.asked);
        self.wake.on_thread(move || Self::once_in(&*item, &*asked))
    }

    fn once_in(item: &dyn LoginItem, asked: &dyn AskedStore) -> Result<(), LoginFailed> {
        if asked.exists() {
            return Ok(());
        }
        asked.mark();
        Self::turn_item(item, true)
    }

    pub fn toggle(&mut self) -> Result<(), LoginFailed> {
        let on = !self
            .on
            .unwrap_or_else(|| self.item.state() == LoginState::On);
        self.looking = None;
        self.looked = None;
        let turned = Self::turn_item(&*self.item, on);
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
        self.asked.clear();
    }

    pub(crate) fn forget_bg(&mut self) {
        self.on = Some(false);
        self.looking = None;
        self.looked = None;
        let item = Arc::clone(&self.item);
        let asked = Arc::clone(&self.asked);
        let _ = self.wake.on_thread(move || {
            let _ = item.unregister();
            asked.clear();
        });
    }

    fn turn_item(item: &dyn LoginItem, on: bool) -> Result<(), LoginFailed> {
        let failed = |detail: String| LoginFailed {
            way: if on { "on" } else { "off" },
            detail,
        };
        if !on {
            return item.unregister().map_err(|why| failed(why.to_string()));
        }
        item.register().map_err(|why| failed(why.to_string()))?;
        if item.state() == LoginState::NeedsApproval {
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
