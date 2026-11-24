// The draft of a New ticket chat as one row in the chat, above its box: "Create in Jira · Task under SHOP-4100", the title, what
// Jira still needs, then "Open ›" (the view of the draft beside the chat) and the one button that writes to Jira. Once a press
// has been answered the row says so, with the ticket's address. Nothing is written to Jira before a press of Create it.
use crate::draft::Draft;
use crate::draftstate::DraftState;
use eframe::egui::{Frame, Margin, OpenUrl, RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;

/// What a press on the draft asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftGo {
    /// Open ›: the view of the draft opens as a pane.
    Open,
    /// Create it, or Create anyway after a possible duplicate; Update KEY for an edit.
    Create {
        anyway: bool,
    },
    Update,
    /// The × beside a link: it comes off the draft.
    Unlink(String),
    /// The title typed in the view, to keep.
    Title(String),
    /// Undo on the change the session made, the chat's own message `n`.
    Undo(i64),
    Close,
}

/// The one button that writes: Create it, Update KEY, or Create anyway after a possible duplicate.
pub struct WriteButton<'a> {
    pub draft: &'a Draft,
    pub state: &'a DraftState,
}

impl WriteButton<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<DraftGo> {
        let duplicate = self
            .state
            .said
            .as_ref()
            .is_some_and(|said| !said.duplicate.is_empty());
        let word = if duplicate {
            "Create anyway".to_string()
        } else {
            self.draft.press_word()
        };
        let pressed = ui
            .add_enabled_ui(!self.state.is_busy(), |ui| widgets::main_button(ui, &word))
            .inner
            .clicked();
        match (pressed, duplicate, self.draft.is_edit()) {
            (false, ..) => None,
            (true, true, _) => Some(DraftGo::Create { anyway: true }),
            (true, false, true) => Some(DraftGo::Update),
            (true, false, false) => Some(DraftGo::Create { anyway: false }),
        }
    }
}

/// The row over the draft's state.
pub struct DraftRow<'a> {
    pub state: &'a DraftState,
}

impl DraftRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<DraftGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        if let Some(said) = self.state.said.as_ref().filter(|said| said.ok) {
            ui.horizontal_wrapped(|ui| {
                prw_ui::controls::dot(ui, t.green, true);
                ui.label(RichText::new(&said.message).color(t.text));
                if !said.link.is_empty() && widgets::link(ui, "Open in Jira", true).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(&said.link));
                }
            });
            return None;
        }
        let draft = self.state.shown.as_ref()?;
        let mut go = None;
        Frame::new()
            .fill(t.raised)
            .inner_margin(Margin::same(theme::SMALL_GAP as i8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(draft.heading())
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                    ui.label(RichText::new(format!("\u{b7} {}", draft.where_())).color(t.muted));
                });
                let title = if draft.summary.is_empty() {
                    "(no title yet)"
                } else {
                    &draft.summary
                };
                ui.add(eframe::egui::Label::new(RichText::new(title).color(t.text)).truncate());
                if !draft.missing.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "Jira still needs: {}. Ask for it in the chat.",
                            draft.missing.join(", ")
                        ))
                        .color(t.amber),
                    );
                }
                if let Some(said) = self
                    .state
                    .said
                    .as_ref()
                    .filter(|said| !said.message.is_empty())
                {
                    ui.label(RichText::new(&said.message).color(t.red));
                }
                ui.horizontal(|ui| {
                    if ui.button("Open \u{203a}").clicked() {
                        go = Some(DraftGo::Open);
                    }
                    go = WriteButton {
                        draft,
                        state: self.state,
                    }
                    .show(ui)
                    .or(go.take());
                });
            });
        go
    }
}
