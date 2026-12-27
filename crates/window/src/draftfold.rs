use crate::copylink::CopyLink;
use crate::folds::Folds;
use crate::ticketasks::TicketAsks;
use crate::ticketbody::TicketBody;
use crate::tickets::DraftRef;
use eframe::egui::{self, Frame, Pos2, RichText, Role, Sense, Stroke, Ui, WidgetInfo};
use prw_ui::theme;
use prw_ui::widgets;

pub struct DraftFold<'a> {
    pub draft: &'a DraftRef,
}

impl DraftFold<'_> {
    pub fn show(&self, ui: &mut Ui, folds: &mut Folds, asks: &mut TicketAsks) {
        let DraftRef { key, name } = self.draft;
        let fold = Folds::draft(key, name);
        let open = folds.open(&fold, false);
        if Self::header(ui, name, open) {
            folds.keep(&fold, !open);
            if !open {
                asks.forget_failed_draft(key, name);
            }
        }
        if !open {
            return;
        }
        asks.want_draft(key, name);
        let t = theme::tokens(ui.ctx());
        let (text, failed) = match asks.draft(key, name) {
            Some(feed) => (
                feed.answer.as_ref().map(|draft| draft.text.clone()),
                feed.failed.clone(),
            ),
            None => (None, None),
        };
        ui.horizontal(|ui| {
            ui.add_space(theme::TREE_STEP);
            ui.vertical(|ui| match (text, failed) {
                (Some(text), _) => {
                    Frame::new()
                        .fill(t.well)
                        .stroke(Stroke::new(1.0, t.hair))
                        .corner_radius(theme::corner())
                        .inner_margin(TicketBody::body_padding())
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some(path) = TicketBody::markdown(ui, &text) {
                                asks.open_file(key, name, path);
                            }
                        });
                    let note = asks.file_note(key, name);
                    if !note.is_empty() {
                        ui.label(RichText::new(note).color(t.red));
                    }
                    Self::copy(ui, &text);
                }
                (None, Some(why)) => {
                    ui.label(RichText::new(why).color(t.red));
                }
                (None, None) => {
                    ui.label(RichText::new("Reading the draft\u{2026}").color(t.muted));
                }
            });
        });
    }

    fn header(ui: &mut Ui, name: &str, open: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let words = format!("Draft \u{b7} {name}");
        let galley = ui.painter().layout_no_wrap(
            words.clone(),
            theme::regular(theme::BODY),
            theme::INHERITED,
        );
        let size = egui::vec2(theme::TREE_STEP + galley.size().x, theme::ROW);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, open, words.as_str()));
        widgets::caret(
            ui,
            Pos2::new(rect.left() + theme::CARET / 2.0, rect.center().y),
            open,
        );
        let colour = if response.hovered() || theme::forced_hover(ui.ctx()) {
            t.text
        } else {
            t.muted
        };
        ui.painter().galley(
            Pos2::new(
                rect.left() + theme::TREE_STEP,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            colour,
        );
        response.clicked()
    }

    fn copy(ui: &mut Ui, text: &str) {
        if CopyLink::show(ui, text, "Copy").clicked() {
            ui.ctx().copy_text(text.to_string());
        }
    }
}
