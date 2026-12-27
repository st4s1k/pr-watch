use crate::undo::{UndoRow, UndoState};
use eframe::egui::{text::LayoutJob, Context, Id, RichText, Style, TextFormat, TextStyle, Ui};
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{self, Foot, Press, Pressed};
use prw_ui::theme::{self, regular, semibold, Palette};
use std::fmt::Write as _;

#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    Close,
    Undo(String),
}

pub struct UndoDialog;

impl UndoDialog {
    pub fn show(ctx: &Context, state: &mut UndoState) -> Option<String> {
        if !state.open {
            return None;
        }
        let modal = Dialog::modal(ctx, Id::unique("prw-undo-last-save"))
            .show(ctx, |ui| Self::body(ui, state));
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::Close,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::Close => {
                state.close();
                None
            }
            Answer::Undo(mark) => Some(mark),
        }
    }

    fn body(ui: &mut Ui, state: &UndoState) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
        let Some(list) = state.feed.answer.as_ref() else {
            ui.label(RichText::new("Undo the last save?").font(semibold(theme::HEADING)));
            ui.add_space(theme::SECTION_GAP);
            match &state.feed.failed {
                Some(why) => {
                    ui.label(RichText::new(why.as_str()).color(t.red));
                }
                None => {
                    ui.label(RichText::new("Reading…").color(t.muted));
                }
            }
            return Self::foot(ui, None, false, false, None);
        };
        if !list.can() {
            ui.label(RichText::new("Nothing to undo").font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            let why = if list.why.is_empty() {
                "There is no earlier save to go back to."
            } else {
                list.why.as_str()
            };
            ui.label(RichText::new(why).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            return Self::foot(ui, None, false, false, None);
        }
        ui.label(RichText::new("Undo the last save?").font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        if !list.at.is_empty() {
            let mut said = format!("It undoes the save of {}", list.at);
            if !list.by.is_empty() {
                let _ = write!(said, ", from {}", list.by);
            }
            said.push('.');
            ui.label(RichText::new(said).color(t.muted));
        }
        ui.label(RichText::new("Only these change:").color(t.muted));
        ui.add_space(theme::ROW_GAP);
        if !list.broken.is_empty() {
            ui.label("config.json: does not read now → the version before the last save");
        }
        for row in &list.rows {
            ui.label(Self::sentence(row, t, ui.style()));
        }
        ui.add_space(theme::SECTION_GAP);
        Self::foot(
            ui,
            Some(&list.mark),
            state.is_undoing(),
            state.is_reading(),
            state.refused().map(|s| s.words.as_str()),
        )
    }

    fn sentence(row: &UndoRow, t: &Palette, style: &Style) -> LayoutJob {
        let mut job = LayoutJob::default();
        for (words, font, ink) in [
            (
                format!("{} · {}", row.section, row.label),
                semibold(theme::BODY),
                t.text,
            ),
            (format!(": {}  ", row.what), regular(theme::BODY), t.text),
            (
                row.key.clone(),
                TextStyle::Monospace.resolve(style),
                t.muted,
            ),
        ] {
            job.append(&words, 0.0, TextFormat::simple(font, ink));
        }
        job
    }

    fn foot(
        ui: &mut Ui,
        mark: Option<&str>,
        undoing: bool,
        reading: bool,
        refused: Option<&str>,
    ) -> Answer {
        let t = theme::tokens(ui.ctx());
        if let Some(why) = refused {
            ui.label(RichText::new(why).color(t.red));
            ui.add_space(theme::ROW_GAP);
        }
        let undo = Press::danger(if undoing {
            "Undoing…"
        } else {
            "Undo these changes"
        })
        .enabled(!undoing && !reading);
        let presses: &[Press] = if mark.is_some() {
            std::slice::from_ref(&undo)
        } else {
            &[]
        };
        let foot = Foot {
            cancel: Some(Press::boxed(if mark.is_some() {
                "Cancel"
            } else {
                "Close"
            })),
            presses,
            first: mark.is_some() && dialogfoot::newly_shown(ui, "undo"),
        };
        match (foot.show(ui), mark) {
            (Pressed::Press(_), Some(mark)) => Answer::Undo(mark.to_string()),
            (Pressed::Cancel, _) => Answer::Close,
            _ => Answer::Waiting,
        }
    }
}
