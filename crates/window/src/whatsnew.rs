// What's new: the dialog the top bar's version button opens, with the notes of the version this copy runs. `prw` reads them from
// the changelog (`GET /api/whatsnew?at=<version>`); the dialog draws them as the update's dialog does and shuts on Close,
// Escape or a click outside.
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::updateline::{Note, UpdateDialog};
use eframe::egui::{Align, Context, Id, Layout, Modal, RichText, Ui};
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The `GET /api/whatsnew` answer: the notes asked for, or why not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct WhatsNew {
    #[serde(deserialize_with = "null_default")]
    pub ok: bool,
    #[serde(deserialize_with = "null_default")]
    pub entries: Vec<Note>,
    #[serde(deserialize_with = "null_default")]
    pub message: String,
}

impl WhatsNew {
    pub fn parse(body: &str) -> Result<WhatsNew, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// The dialog while it is open: the version it names and the read of its notes.
pub struct WhatsNewState {
    version: String,
    reading: Option<Receiver<Result<WhatsNew, String>>>,
    answer: Option<Result<WhatsNew, String>>,
}

impl WhatsNewState {
    /// Opens the dialog for `version` and reads its notes.
    pub fn open(version: &str, prw: &dyn Prw) -> Self {
        WhatsNewState {
            version: version.into(),
            reading: Some(prw.whats_new(version.into())),
            answer: None,
        }
    }

    /// Whether the read is in flight.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    fn poll(&mut self) {
        let Some(receiver) = &self.reading else {
            return;
        };
        match receiver.try_recv() {
            Ok(answer) => self.answer = Some(answer),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.answer = Some(Err("Reading What's new ended without an answer".into()));
            }
        }
        self.reading = None;
    }
}

/// The dialog "What's new" over the window.
pub struct WhatsNewDialog;

impl WhatsNewDialog {
    /// Draws the dialog while one is open. Close, Escape and a click outside shut it.
    pub fn show(ctx: &Context, open: &mut Option<WhatsNewState>) {
        let Some(state) = open.as_mut() else {
            return;
        };
        state.poll();
        let modal = Modal::new(Id::unique("prw-whats-new")).show(ctx, |ui| Self::body(ui, state));
        if modal.inner || modal.should_close() {
            *open = None;
        }
    }

    /// The head, the notes and Close; gives whether Close was pressed.
    fn body(ui: &mut Ui, state: &WhatsNewState) -> bool {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
        ui.label(RichText::new("What's new").font(semibold(theme::HEADING)));
        ui.label(RichText::new(format!("Version {}", state.version)).color(t.muted));
        ui.add_space(theme::SECTION_GAP);
        match &state.answer {
            None => {
                ui.label(RichText::new("Reading…").color(t.muted));
            }
            Some(Err(why)) => {
                ui.label(RichText::new(why).color(t.red));
            }
            Some(Ok(news)) if !news.ok => {
                let said = format!("What's new could not be read: {}", news.message);
                ui.label(RichText::new(said).color(t.red));
            }
            Some(Ok(news)) if news.entries.is_empty() => {
                ui.label(RichText::new("No changelog entry for this version.").color(t.muted));
            }
            Some(Ok(news)) => UpdateDialog::notes(ui, &news.entries),
        }
        ui.add_space(theme::SECTION_GAP);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            widgets::main_button(ui, "Close").clicked()
        })
        .inner
    }
}
