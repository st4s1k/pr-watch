use crate::chatstate::ChatUse;
use crate::folds::Folds;
use crate::tickets::OtherQuestion;
use eframe::egui::{self, Pos2, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo};
use prw_ui::chatbutton::ChatButton;
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

const NOTE: &str = "Note";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionAction {
    Chat(ChatUse),
    Dismiss { key: String, id: String },
}

pub struct QuestionsBand<'a> {
    pub questions: &'a [OtherQuestion],
    pub folds: &'a mut Folds,
}

impl QuestionsBand<'_> {
    pub fn show(&mut self, ui: &mut Ui) -> Option<QuestionAction> {
        if self.questions.is_empty() || !self.fold_open(ui) {
            return None;
        }
        let has_note = self.questions.iter().any(Self::is_note);
        let mut action = None;
        for question in self.questions {
            if let Some(hit) = Self::row(ui, question, has_note) {
                action = Some(hit);
            }
        }
        action
    }

    pub fn is_note(q: &OtherQuestion) -> bool {
        q.kind == "note" || q.blocks.is_empty()
    }

    fn fold_open(&mut self, ui: &mut Ui) -> bool {
        let waiting = self.questions.iter().filter(|q| q.answer.is_none()).count();
        let count = if waiting > 0 {
            waiting.to_string()
        } else {
            String::new()
        };
        let key = Folds::status("questions");
        let was = self.folds.open(&key, true);
        let mut open = was;
        widgets::fold_header(
            ui,
            "Questions",
            &count,
            FoldNote::default(),
            None,
            &mut open,
        );
        if open != was {
            self.folds.keep(&key, open);
        }
        open
    }

    fn blocks(q: &OtherQuestion) -> String {
        if Self::is_note(q) {
            NOTE.to_string()
        } else {
            format!("Blocks {}", q.blocks)
        }
    }

    fn row(ui: &mut Ui, q: &OtherQuestion, has_note: bool) -> Option<QuestionAction> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::TICKET_ROW),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, q.title.as_str()));
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let cy = rect.center().y;
        let far_right = rect.right() - theme::PAD - theme::ICON_BUTTON.x / 2.0;
        let mut action = None;
        let chat_cx = if has_note {
            if Self::is_note(q) {
                let dismiss_cell =
                    Rect::from_center_size(Pos2::new(far_right, cy), theme::ICON_BUTTON);
                let mut dismiss_slot = ui.new_child(UiBuilder::new().max_rect(dismiss_cell));
                if controls::close_mark(&mut dismiss_slot, &format!("Dismiss {}", q.title))
                    .clicked()
                {
                    action = Some(QuestionAction::Dismiss {
                        key: q.key.clone(),
                        id: q.id.clone(),
                    });
                }
            }
            far_right - (theme::ICON_BUTTON.x + theme::GAP.x)
        } else {
            far_right
        };
        let cell = Rect::from_center_size(Pos2::new(chat_cx, cy), theme::ICON_BUTTON);
        let chat = ChatButton {
            about: &q.title,
            words: false,
            unread: false,
        };
        let mut slot = ui.new_child(UiBuilder::new().max_rect(cell));
        if chat.show(&mut slot).clicked() {
            action = Some(QuestionAction::Chat(ChatUse::question(&q.key, &q.id)));
        }
        let blocks = Self::blocks(q);
        let ink = if q.kind == "blocks" { t.amber } else { t.faint };
        let words = ui
            .painter()
            .layout_no_wrap(blocks, theme::regular(theme::BODY), ink);
        let right = cell.left() - theme::WIDE_GAP;
        let at = Pos2::new(right - words.size().x, cy - words.size().y / 2.0);
        ui.painter().galley(at, words, ink);
        let left = rect.left() + theme::PAD + theme::TREE_STEP;
        let key = ui
            .painter()
            .layout_no_wrap(q.key.clone(), theme::regular(theme::BODY), t.muted);
        let key_w = key.size().x;
        ui.painter()
            .galley(Pos2::new(left, cy - key.size().y / 2.0), key, t.muted);
        let title_left = left + key_w + theme::WIDE_GAP;
        let room = (at.x - theme::WIDE_GAP - title_left).max(0.0);
        let title = widgets::truncated(ui, &q.title, theme::regular(theme::BODY), t.text, room);
        ui.painter().galley(
            Pos2::new(title_left, cy - title.size().y / 2.0),
            title,
            t.text,
        );
        action
    }
}
