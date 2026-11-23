// Settings › Updates › Check for updates: a link that looks for a new release now (`POST /api/update/check`) and says what `prw`
// found under it: "up to date", "v1.2.0 is available", or why the look failed. A second press while one runs does nothing.
use crate::prw::Prw;
use eframe::egui::{RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The look for an update: the one in flight and what the last one said.
#[derive(Default)]
pub struct UpdateCheck {
    running: Option<Receiver<Result<String, String>>>,
    said: Option<Result<String, String>>,
}

impl UpdateCheck {
    /// Looks for a release, unless a look runs.
    pub fn press(&mut self, prw: &dyn Prw) {
        if self.running.is_none() {
            self.said = None;
            self.running = Some(prw.update_check());
        }
    }

    /// Takes the answer when it has come.
    pub fn poll(&mut self) {
        let Some(receiver) = &self.running else {
            return;
        };
        match receiver.try_recv() {
            Ok(answer) => self.said = Some(answer),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.said = Some(Err("Looking for updates ended without an answer".into()));
            }
        }
        self.running = None;
    }

    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    /// The link, and under it "Looking for updates…" or what the last look found; gives whether the link was pressed.
    pub fn ui(&self, ui: &mut Ui) -> bool {
        let t = theme::tokens(ui.ctx());
        let pressed = widgets::link(ui, "Check for updates", false)
            .on_hover_text("Look for a new version of PR Watch now")
            .clicked();
        match (&self.running, &self.said) {
            (Some(_), _) => {
                ui.label(RichText::new("Looking for updates…").color(t.muted));
            }
            (None, Some(Ok(words))) => {
                ui.label(RichText::new(words).color(t.green));
            }
            (None, Some(Err(why))) => {
                ui.label(RichText::new(why).color(t.red));
            }
            (None, None) => {}
        }
        pressed
    }
}
