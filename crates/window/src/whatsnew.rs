use crate::fileopens::FileOpens;
use crate::prw::Prw;
use crate::reading::Reading;
use crate::updateline::UpdateDialog;
use eframe::egui::{Align, Context, Id, Layout, RichText, Ui};
pub use prw_answers::whatsnew::WhatsNew;
use prw_ui::dialog::Dialog;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

enum NewsGo {
    Stay,
    Close,
    Open(PathBuf),
}

pub struct WhatsNewState {
    reading: Option<Receiver<Result<WhatsNew, String>>>,
    answer: Option<Result<WhatsNew, String>>,
    files: FileOpens,
}

impl WhatsNewState {
    pub fn open(version: &str, prw: &dyn Prw) -> Self {
        WhatsNewState {
            reading: Some(prw.whats_new(version.into())),
            answer: None,
            files: FileOpens::default(),
        }
    }

    fn poll(&mut self) {
        self.files.poll();
        let Some(receiver) = &self.reading else {
            return;
        };
        let Some(answer) = Reading::recv(receiver, "Reading What's new") else {
            return;
        };
        self.answer = Some(answer);
        self.reading = None;
    }
}

pub struct WhatsNewDialog;

impl WhatsNewDialog {
    pub fn show(ctx: &Context, open: &mut Option<WhatsNewState>, prw: &dyn Prw) {
        let Some(state) = open.as_mut() else {
            return;
        };
        state.poll();
        let modal =
            Dialog::modal(ctx, Id::unique("prw-whats-new")).show(ctx, |ui| Self::body(ui, state));
        let dismissed = modal.should_close();
        let closed = match modal.inner {
            NewsGo::Open(path) => {
                state.files.open(prw, path);
                false
            }
            NewsGo::Close => true,
            NewsGo::Stay => false,
        };
        if closed || dismissed {
            *open = None;
        }
    }

    fn body(ui: &mut Ui, state: &WhatsNewState) -> NewsGo {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
        ui.label(RichText::new("What's new").font(semibold(theme::HEADING)));
        ui.add_space(theme::SECTION_GAP);
        let mut file = None;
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
            Some(Ok(news)) => file = UpdateDialog::notes(ui, &news.entries),
        }
        if !state.files.note().is_empty() {
            ui.label(RichText::new(state.files.note()).color(t.red));
        }
        ui.add_space(theme::SECTION_GAP);
        let closed = ui
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::main_button(ui, "Close").clicked()
            })
            .inner;
        match file {
            Some(path) => NewsGo::Open(path),
            None if closed => NewsGo::Close,
            None => NewsGo::Stay,
        }
    }
}
