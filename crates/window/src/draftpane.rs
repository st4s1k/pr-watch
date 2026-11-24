// The Draft pane: the New ticket chat's draft as Jira will show it, a tab of the main group where the list was, so the chat stays
// beside it and usable. The fields stand on the left (the title is the one you edit; Relates to has a × for each link, which
// takes it off the draft), the body in the middle (an edit's as a diff against the description now in Jira), Create it at the
// foot. A change the session makes shows "Updated 14:41 · what · Undo". A refusal shows its words; a ticket that may be the same
// asks "Create anyway". Nothing goes to Jira before that press.
use crate::chattext::ChatView;
use crate::draft::Draft;
use crate::draftrow::{DraftGo, WriteButton};
use crate::draftstate::DraftState;
use eframe::egui::{
    Align, Frame, Layout, Margin, OpenUrl, Panel, RichText, ScrollArea, TextEdit, Ui,
};
use egui_extras::{Size, StripBuilder};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;

/// How wide the column of fields is.
const FIELDS: f32 = 280.0;

/// The pane over the draft's state.
pub struct DraftPane<'a> {
    pub state: &'a mut DraftState,
}

impl DraftPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<DraftGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let Some(draft) = self.state.shown.clone() else {
            let words = if self.state.is_created() {
                "The ticket was created."
            } else {
                "No draft yet. The chat's session drafts it."
            };
            ui.add_space(theme::WIDE_GAP);
            ui.horizontal(|ui| {
                ui.add_space(theme::PAD);
                ui.label(RichText::new(words).color(t.muted));
            });
            return None;
        };
        let margin = Margin::symmetric(theme::KIT_MARGIN, theme::SMALL_GAP as i8);
        Frame::new().inner_margin(margin).show(ui, |ui| {
            self.head(ui, &draft, &mut go);
            Panel::bottom("draft_foot")
                .frame(Frame::new().fill(t.bg))
                .show_separator_line(false)
                .show(ui, |ui| self.foot(ui, &draft, &mut go));
            StripBuilder::new(ui)
                .size(Size::exact(FIELDS))
                .size(Size::remainder())
                .horizontal(|mut strip| {
                    strip.cell(|ui| self.fields(ui, &draft, &mut go));
                    strip.cell(|ui| self.read(ui, &draft, &mut go));
                });
        });
        go
    }

    /// "Create in Jira" with its first line under it, and the Close ×.
    fn head(&self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(draft.heading())
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
                let mut line = draft.lines.first().cloned().unwrap_or_default();
                for link in &draft.links {
                    line.push_str(&format!(" \u{b7} {link}"));
                }
                ui.label(RichText::new(line).color(t.muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if widgets::icon_button(ui, Icon::Cross, "Close the draft", false).clicked() {
                    *go = Some(DraftGo::Close);
                }
            });
        });
    }

    /// The foot: what a refusal said, then Close and the button that writes.
    fn foot(&self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        if let Some(said) = self
            .state
            .said
            .as_ref()
            .filter(|said| !said.ok && !said.message.is_empty())
        {
            ui.label(RichText::new(&said.message).color(t.red));
        }
        if let Some(said) = self.state.said.as_ref().filter(|said| said.ok) {
            ui.horizontal_wrapped(|ui| {
                prw_ui::controls::dot(ui, t.green, true);
                ui.label(RichText::new(&said.message).color(t.text));
                if !said.link.is_empty() && widgets::link(ui, "Open in Jira", true).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(&said.link));
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Nothing goes to Jira before Create it.").color(t.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                *go = WriteButton {
                    draft,
                    state: &*self.state,
                }
                .show(ui)
                .or(go.take());
                if ui.button("Close").clicked() {
                    *go = Some(DraftGo::Close);
                }
            });
        });
    }

    /// One field: its name over its value.
    fn field(ui: &mut Ui, name: &str, value: impl FnOnce(&mut Ui)) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::TIGHT_GAP);
        ui.label(RichText::new(name).color(t.muted).small());
        value(ui);
    }

    /// The fields: the title, which you edit, and what `prw` read of the rest.
    fn fields(&mut self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        ScrollArea::vertical().id_salt("draft_fields").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(FIELDS - theme::SMALL_GAP);
            let label = ui.label(RichText::new("Title").color(t.muted).small());
            let edit = ui.add(TextEdit::singleline(&mut self.state.title).desired_width(f32::INFINITY));
            let edit = edit.labelled_by(label.id);
            if edit.lost_focus() {
                *go = Some(DraftGo::Title(self.state.title.clone()));
            }
            if draft.is_edit() {
                ui.label(RichText::new(format!("Was: {}", draft.before.summary)).color(t.muted));
            } else {
                Self::field(ui, "Type", |ui| {
                    ui.label(if draft.kind.is_empty() { "(not set)" } else { &draft.kind });
                });
                let parent = if draft.kind == "Sub-task" { "Parent" } else { "Epic" };
                Self::field(ui, parent, |ui| {
                    ui.label(if draft.parent.is_empty() { "(none)" } else { &draft.parent });
                });
                Self::field(ui, "Relates to", |ui| self.links(ui, draft, go));
                if !draft.like.is_empty() {
                    let copied = if draft.copied.is_empty() {
                        "nothing".to_string()
                    } else {
                        draft.copied.join(" \u{b7} ")
                    };
                    Self::field(ui, &format!("Copied from {}", draft.like), |ui| {
                        ui.label(copied);
                    });
                }
                let empty = if draft.empty.is_empty() {
                    "nothing".to_string()
                } else {
                    draft.empty.join(" \u{b7} ")
                };
                Self::field(ui, "Left empty", |ui| {
                    ui.label(empty);
                });
            }
            ui.add_space(theme::SMALL_GAP);
            ui.label(
                RichText::new("The title is the only field you edit here. Everything else you change in the chat.")
                    .color(t.faint)
                    .small(),
            );
        });
    }

    /// The links the draft makes, each with a × that takes it off.
    fn links(&self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        if draft.links.is_empty() {
            ui.label("(none)");
        }
        for link in &draft.links {
            ui.horizontal(|ui| {
                ui.label(link);
                let name = format!("Remove {link}");
                let remove = ui.add_enabled_ui(!self.state.is_busy(), |ui| {
                    widgets::icon_button(ui, Icon::Cross, &name, false)
                });
                if remove
                    .inner
                    .on_hover_text("Take this link off the draft")
                    .clicked()
                {
                    *go = Some(DraftGo::Unlink(Draft::link_key(link).to_string()));
                }
            });
        }
    }

    /// The body as Jira will show it, with the note of the newest change above it.
    fn read(&mut self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        let noted = self.state.noted;
        ScrollArea::vertical()
            .id_salt("draft_body")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(change) = draft.change.as_ref().filter(|change| change.n > noted) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("Updated {}", change.clock()))
                                .font(theme::semibold(theme::BODY))
                                .color(t.text),
                        );
                        ui.label(
                            RichText::new(format!("\u{b7} {} \u{b7}", change.what()))
                                .color(t.muted),
                        );
                        if change.undone {
                            ui.label(RichText::new("Undone").color(t.faint));
                        } else if change.can_undo() && widgets::link(ui, "Undo", false).clicked() {
                            *go = Some(DraftGo::Undo(change.n));
                        }
                    });
                }
                // a new ticket's body is shown as Jira will show it; an edit's is the diff against the description now in Jira
                match &draft.body.diff {
                    Some(_) => draft.body.show(ui, &mut self.state.folds),
                    None if draft.body.body.trim().is_empty() => {
                        ui.label(RichText::new("(no body yet)").color(t.muted));
                    }
                    None => ChatView {
                        text: &draft.body.body,
                    }
                    .show(ui),
                }
            });
    }
}
