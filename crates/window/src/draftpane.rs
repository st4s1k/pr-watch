use crate::chattext::ChatView;
use crate::draft::Draft;
use crate::draftbody::DraftBodyView;
use crate::draftrow::{DraftGo, WriteButton};
use crate::draftstate::DraftState;
use crate::sendkey::SendKey;
use eframe::egui::emath::GuiRounding;
use eframe::egui::epaint::RectShape;
use eframe::egui::{
    Align, Align2, Frame, Label, Margin, OpenUrl, Panel, Response, RichText, ScrollArea, Shape,
    StrokeKind, TextEdit, TextStyle, Ui,
};
use egui_extras::{Size, StripBuilder};
use prw_ui::controls;
use prw_ui::density::Density;
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme;
use prw_ui::widgets;

const FIELDS: f32 = 280.0;
const TITLE_ROWS: usize = 2;
const TITLE_MAX_ROWS: f32 = 3.0;

pub struct DraftPane<'a> {
    pub state: &'a mut DraftState,
}

impl DraftPane<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<DraftGo> {
        crate::profile_fn!();
        let mut go = None;
        let Some(draft) = self.state.shown.clone() else {
            let words = if self.state.is_created() {
                "The ticket was created."
            } else {
                "No draft yet. The chat's session drafts it."
            };
            ui.add_space(theme::WIDE_GAP);
            ui.horizontal(|ui| {
                let t = theme::tokens(ui.ctx());
                ui.add_space(theme::PAD);
                ui.label(RichText::new(words).color(t.muted));
            });
            return None;
        };
        let margin = Margin::symmetric(theme::KIT_MARGIN, theme::SMALL_MARGIN);
        Frame::new().inner_margin(margin).show(ui, |ui| {
            Self::head(ui, &draft, &mut go);
            ui.add_space(theme::SMALL_GAP);
            Panel::bottom("draft_foot")
                .frame(Frame::new().inner_margin(Margin {
                    top: theme::SMALL_MARGIN,
                    ..Margin::ZERO
                }))
                .show_separator_line(false)
                .show(ui, |ui| self.foot(ui, &draft, &mut go));
            if Density::of_ui(ui).is_wide() {
                StripBuilder::new(ui)
                    .size(Size::exact(FIELDS))
                    .size(Size::remainder())
                    .horizontal(|mut strip| {
                        strip.cell(|ui| self.fields(ui, &draft, &mut go));
                        strip.cell(|ui| self.read(ui, &draft, &mut go));
                    });
            } else {
                ScrollArea::vertical()
                    .id_salt("draft_narrow")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.fields_content(ui, &draft, &mut go);
                        ui.add_space(theme::SMALL_GAP);
                        ui.separator();
                        ui.add_space(theme::SMALL_GAP);
                        self.read_content(ui, &draft, &mut go);
                    });
            }
        });
        go
    }

    fn head(ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        SplitRow::single(SplitRow::icon_button_w())
            .align(Align::Min)
            .show(
                ui,
                |ui| {
                    ui.vertical(|ui| {
                        ui.add(
                            Label::new(
                                RichText::new(draft.heading())
                                    .font(theme::semibold(theme::TITLE))
                                    .color(t.text),
                            )
                            .truncate(),
                        );
                        ui.add(
                            Label::new(RichText::new(&draft.words.under).color(t.muted)).truncate(),
                        );
                    });
                },
                |ui| {
                    if controls::close_mark(ui, "Close the draft").clicked() {
                        *go = Some(DraftGo::Close);
                    }
                },
            );
    }

    fn foot(&self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        if !self.state.file_note().is_empty() {
            ui.label(RichText::new(self.state.file_note()).color(t.red));
        }
        if let Some(said) = self
            .state
            .said
            .as_ref()
            .filter(|said| !said.ok && !said.message.is_empty())
        {
            ui.label(RichText::new(&said.message).color(t.red));
        }
        if let Some(said) = self.state.said.as_ref().filter(|_| self.state.is_created()) {
            ui.horizontal_wrapped(|ui| {
                prw_ui::controls::dot(ui, t.green, true);
                ui.label(RichText::new(&said.message).color(t.text));
                if !said.link.is_empty() && widgets::link(ui, "Open in Jira", true).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(&said.link));
                }
            });
            return;
        }
        let write = WriteButton {
            draft,
            state: &*self.state,
        };
        let right_w = SplitRow::sum_w(
            ui,
            &[
                SplitRow::button_w(ui, "Close", false),
                SplitRow::button_w(ui, "Discard", false),
                SplitRow::main_button_w(ui, write.word()),
            ],
        );
        SplitRow::wrap(right_w, theme::KIT_INLINE_WIDTH).show(
            ui,
            |ui| {
                let words = format!("Nothing goes to Jira before {}.", write.word());
                ui.label(RichText::new(words).color(t.muted));
            },
            |ui| {
                if controls::hand_button(ui, "Close").clicked() {
                    *go = Some(DraftGo::Close);
                }
                if ui
                    .add_enabled_ui(!self.state.is_busy(), |ui| {
                        controls::danger_button(ui, None, "Discard")
                    })
                    .inner
                    .clicked()
                {
                    *go = Some(DraftGo::Discard);
                }
                *go = write.show(ui).or(go.take());
            },
        );
    }

    fn field(ui: &mut Ui, name: impl Into<String>, value: impl FnOnce(&mut Ui)) {
        let t = theme::tokens(ui.ctx());
        ui.add_space(theme::SMALL_GAP);
        ui.label(RichText::new(name).color(t.muted).small());
        value(ui);
    }

    fn fields(&mut self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        crate::profile_fn!();
        ScrollArea::vertical()
            .id_salt("draft_fields")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(FIELDS - theme::SMALL_GAP);
                self.fields_content(ui, draft, go);
            });
    }

    fn title(ui: &mut Ui, title: &mut String) -> Response {
        let id = ui.make_persistent_id("draft_title");
        let padding = ui.spacing().button_padding;
        let row = ui
            .text_style_height(&TextStyle::Body)
            .round_to_pixels(ui.pixels_per_point());
        let max_height = row * TITLE_MAX_ROWS + padding.y * 2.0;
        let ended = ui.memory(|memory| memory.has_focus(id)) && SendKey::take(ui, id);
        let back = ui.painter().add(Shape::Noop);
        let field = ScrollArea::vertical()
            .id_salt((id, "scroll"))
            .auto_shrink([false, true])
            .min_scrolled_height(max_height)
            .max_height(max_height)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(title)
                        .id(id)
                        .return_key(None)
                        .align(Align2::LEFT_CENTER)
                        .desired_rows(TITLE_ROWS)
                        .desired_width(f32::INFINITY)
                        .frame(Frame::NONE.inner_margin(padding)),
                )
            });
        let edit = field.inner;
        if edit.changed() {
            *title = title.replace(['\r', '\n'], " ");
        }
        if ended {
            edit.surrender_focus();
        }
        let visuals = ui.visuals();
        let look = ui.style().interact(&edit);
        let stroke = if edit.has_focus() {
            visuals.selection.stroke
        } else {
            look.bg_stroke
        };
        let well = RectShape::new(
            field.inner_rect.intersect(edit.rect),
            look.corner_radius,
            visuals.text_edit_bg_color(),
            stroke,
            StrokeKind::Inside,
        );
        ui.painter().set(back, well);
        edit
    }

    fn fields_content(&mut self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        let label = ui.label(RichText::new("Title").color(t.muted).small());
        let edit = Self::title(ui, &mut self.state.title).labelled_by(label.id);
        if edit.lost_focus() {
            *go = Some(DraftGo::Title(self.state.title.clone()));
        }
        if draft.is_edit() {
            if draft.before.summary != draft.summary {
                ui.label(RichText::new(format!("Was: {}", draft.before.summary)).color(t.muted));
            }
        } else {
            Self::field(ui, "Type", |ui| {
                ui.label(if draft.kind.is_empty() {
                    "(not set)"
                } else {
                    &draft.kind
                });
            });
            let parent = if draft.kind == "Sub-task" {
                "Parent"
            } else {
                "Epic"
            };
            Self::field(ui, parent, |ui| {
                ui.label(if draft.parent.is_empty() {
                    "(none)"
                } else {
                    &draft.parent
                });
            });
            let related = Self::related(draft);
            let name = if related.is_some() {
                "Relates to"
            } else {
                "Links"
            };
            let shown = related.unwrap_or_else(|| draft.links.iter().map(String::as_str).collect());
            Self::field(ui, name, |ui| self.links(ui, draft, &shown, go));
            if !draft.like.is_empty() {
                let copied = if draft.copied.is_empty() {
                    "nothing".to_string()
                } else {
                    draft.copied.join(" \u{b7} ")
                };
                Self::field(ui, format!("Copied from {}", draft.like), |ui| {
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
        let note = if draft.is_edit() || draft.links.is_empty() {
            "Edit the title here. Change the rest in the chat."
        } else {
            "Edit the title here and take a link off with \u{d7}. Change the rest in the chat."
        };
        ui.label(RichText::new(note).color(t.faint).small());
    }

    fn related(draft: &Draft) -> Option<Vec<&str>> {
        draft
            .links
            .iter()
            .map(|link| {
                let key = Draft::link_key(link);
                (link.strip_prefix("relates to ") == Some(key)).then_some(key)
            })
            .collect()
    }

    fn links(&self, ui: &mut Ui, draft: &Draft, shown: &[&str], go: &mut Option<DraftGo>) {
        crate::profile_fn!();
        if draft.links.is_empty() {
            ui.label("(none)");
        }
        let named = draft.links.iter().zip(&draft.words.removes);
        for ((link, name), words) in named.zip(shown) {
            ui.horizontal(|ui| {
                ui.label(*words);
                let remove = ui.add_enabled_ui(!self.state.is_busy(), |ui| {
                    widgets::icon_button(ui, Icon::Cross, name, false)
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

    fn read(&mut self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        crate::profile_fn!();
        ScrollArea::vertical()
            .id_salt("draft_body")
            .auto_shrink([false, false])
            .show(ui, |ui| self.read_content(ui, draft, go));
    }

    fn read_content(&mut self, ui: &mut Ui, draft: &Draft, go: &mut Option<DraftGo>) {
        let t = theme::tokens(ui.ctx());
        let noted = self.state.noted;
        if let Some(change) = draft.change.as_ref().filter(|change| change.n > noted) {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(&draft.words.updated)
                        .font(theme::semibold(theme::BODY))
                        .color(t.text),
                );
                ui.label(RichText::new(format!("\u{b7} {} \u{b7}", change.what())).color(t.muted));
                if change.undone {
                    ui.label(RichText::new("Undone").color(t.faint));
                } else if change.can_undo() && widgets::link(ui, "Undo", false).clicked() {
                    *go = Some(DraftGo::Undo(change.n));
                }
            });
        }
        match &draft.body.diff {
            Some(_) => DraftBodyView::show(&draft.body, ui, &mut self.state.folds),
            None if draft.body.body.trim().is_empty() => {
                ui.label(RichText::new("(no body yet)").color(t.muted));
            }
            None => {
                let shown = ChatView {
                    blocks: &draft.blocks,
                }
                .show(ui);
                if let Some(file) = shown.file {
                    *go = Some(DraftGo::File(file));
                }
            }
        }
    }
}
