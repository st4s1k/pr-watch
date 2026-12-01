use crate::draft::Draft;
use crate::draftstate::DraftState;
use eframe::egui::{Frame, Margin, OpenUrl, RichText, Ui};
use prw_ui::theme;
use prw_ui::widgets;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DraftGo {
    Open,
    Create { anyway: bool },
    Update,
    Unlink(String),
    Title(String),
    Undo(i64),
    Close,
}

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
            "Create anyway"
        } else {
            &self.draft.words.press
        };
        let pressed = ui
            .add_enabled_ui(!self.state.is_busy(), |ui| widgets::main_button(ui, word))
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

pub struct DraftRow<'a> {
    pub state: &'a DraftState,
}

impl DraftRow<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<DraftGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        if let Some(said) = self.state.said.as_ref().filter(|_| self.state.is_created()) {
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
                    ui.label(RichText::new(&draft.words.place).color(t.muted));
                });
                let title = if draft.summary.is_empty() {
                    "(no title yet)"
                } else {
                    &draft.summary
                };
                ui.add(eframe::egui::Label::new(RichText::new(title).color(t.text)).truncate());
                if !draft.words.needs.is_empty() {
                    ui.label(RichText::new(&draft.words.needs).color(t.amber));
                }
                if let Some(said) = self
                    .state
                    .said
                    .as_ref()
                    .filter(|said| !said.ok && !said.message.is_empty())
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
