use crate::fileopens::FileOpens;
use crate::notesview::ParsedNotes;
use crate::prw::Prw;
use crate::reading::Reading;
use crate::updatenews::UpdateNews;
use eframe::egui::{Context, Id, RichText, Ui};
pub use prw_answers::whatsnew::WhatsNew;
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{self, Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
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
    notes: ParsedNotes,
    never_again: Option<bool>,
}

impl WhatsNewState {
    pub fn open(version: &str, prw: &dyn Prw) -> Self {
        WhatsNewState {
            reading: Some(prw.whats_new(version.into())),
            answer: None,
            files: FileOpens::default(),
            notes: ParsedNotes::default(),
            never_again: None,
        }
    }

    pub fn after_update(news: WhatsNew) -> Self {
        WhatsNewState {
            reading: None,
            answer: Some(Ok(news)),
            files: FileOpens::default(),
            notes: ParsedNotes::default(),
            never_again: Some(false),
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
    pub fn show(
        ctx: &Context,
        open: &mut Option<WhatsNewState>,
        news: &mut UpdateNews,
        prw: &dyn Prw,
    ) {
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
            if let Some(never_again) = state.never_again {
                news.closed(closed && never_again, prw);
            }
            *open = None;
        }
    }

    fn body(ui: &mut Ui, state: &mut WhatsNewState) -> NewsGo {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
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
            Some(Ok(news)) => file = state.notes.show(ui, &news.entries),
        }
        if !state.files.note().is_empty() {
            ui.label(RichText::new(state.files.note()).color(t.red));
        }
        ui.add_space(theme::SECTION_GAP);
        if let Some(never_again) = &mut state.never_again {
            controls::checkbox(ui, never_again, "Don't show this after updates");
            ui.add_space(theme::SECTION_GAP);
        }
        let foot = Foot {
            cancel: Some(Press::boxed("Close")),
            presses: &[],
            first: dialogfoot::newly_shown(ui, "whats-new"),
        };
        let closed = foot.show(ui) == Pressed::Cancel;
        match file {
            Some(path) => NewsGo::Open(path),
            None if closed => NewsGo::Close,
            None => NewsGo::Stay,
        }
    }
}
