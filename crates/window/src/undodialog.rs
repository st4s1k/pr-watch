// Undo last save, drawn: a dialog over the window that lists only what the undo changes back ("Checking · Check PRs every: 15 min
// → 5 min"), with Cancel and a red Undo these changes; or "Nothing to undo" and why. Escape, a click outside and Cancel change
// nothing.
use crate::undo::UndoState;
use eframe::egui::{Align, Context, Id, Layout, Modal, RichText, Ui};
use prw_ui::question;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;

/// What the person answered this frame.
#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    Close,
    Undo(String),
}

/// The dialog over its state.
pub struct UndoDialog;

impl UndoDialog {
    /// Draws the dialog while it is open; the mark of the list to undo, when Undo was pressed.
    pub fn show(ctx: &Context, state: &mut UndoState) -> Option<String> {
        if !state.open {
            return None;
        }
        let modal =
            Modal::new(Id::unique("prw-undo-last-save")).show(ctx, |ui| Self::body(ui, state));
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
        ui.set_max_width(theme::DIALOG_WIDTH);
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
            return Self::foot(ui, None, false, None);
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
            return Self::foot(ui, None, false, None);
        }
        ui.label(RichText::new("Undo the last save?").font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        let mut said = String::new();
        if !list.at.is_empty() {
            said.push_str(&format!(
                "It undoes the save of {}",
                list.at.replace('T', " ").trim_end_matches('Z')
            ));
            if !list.by.is_empty() {
                said.push_str(&format!(", from {}", list.by));
            }
            said.push_str(". ");
        }
        said.push_str("Only these change:");
        ui.label(RichText::new(said).color(t.muted));
        ui.add_space(theme::ROW_GAP);
        if !list.broken.is_empty() {
            ui.label("config.json: does not read now → the version before the last save");
        }
        for row in &list.rows {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} · {}", row.section, row.label))
                        .font(semibold(theme::BODY))
                        .color(t.text),
                );
                ui.label(RichText::new(format!(": {}", row.what)).color(t.text));
                ui.label(RichText::new(&row.key).monospace().color(t.dim));
            });
        }
        ui.add_space(theme::SECTION_GAP);
        Self::foot(
            ui,
            Some(&list.mark),
            state.is_undoing(),
            state.refused().map(|s| s.words.as_str()),
        )
    }

    /// The foot: Cancel (Close when there is nothing to undo) and, with a list, Undo these changes in red.
    fn foot(ui: &mut Ui, mark: Option<&str>, undoing: bool, refused: Option<&str>) -> Answer {
        let t = theme::tokens(ui.ctx());
        if let Some(why) = refused {
            ui.label(RichText::new(why).color(t.red));
            ui.add_space(theme::ROW_GAP);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let undo = mark.map(|_| {
                ui.add_enabled_ui(!undoing, |ui| {
                    widgets::stop_link(
                        ui,
                        if undoing {
                            "Undoing…"
                        } else {
                            "Undo these changes"
                        },
                    )
                })
                .inner
            });
            question::framed(ui);
            let close = ui.button(if mark.is_some() { "Cancel" } else { "Close" });
            match (undo.is_some_and(|u| u.clicked()), close.clicked(), mark) {
                (true, _, Some(mark)) => Answer::Undo(mark.to_string()),
                (_, true, _) => Answer::Close,
                _ => Answer::Waiting,
            }
        })
        .inner
    }
}
