use crate::chatstate::ChatUse;
use crate::folds::Folds;
use crate::tickets::OtherQuestion;
use eframe::egui::{self, Color32, Pos2, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo};
use prw_ui::chatbutton::ChatButton;
use prw_ui::controls;
use prw_ui::parts::text_width;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

const NOTE: &str = "Note";
const NOTE_COLUMN: f32 = theme::ICON_BUTTON.x + theme::GAP.x;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionAction {
    Chat(ChatUse),
    Dismiss { key: String, id: String },
}

#[derive(Clone, Copy)]
enum RowShape {
    OneLine,
    BlocksBelow,
}

impl RowShape {
    fn of(ui: &Ui, q: &OtherQuestion, blocks: &str, has_note: bool) -> Self {
        let width = |words: &str| text_width(ui.ctx(), words, theme::regular(theme::BODY));
        let icons = theme::ICON_BUTTON.x + if has_note { NOTE_COLUMN } else { 0.0 };
        let needed = theme::PAD * 2.0
            + theme::TREE_STEP
            + width(&q.key)
            + width(&q.title).min(theme::TICKET_TITLE_MIN)
            + width(blocks)
            + icons
            + theme::WIDE_GAP * 3.0;
        if needed <= ui.available_width() {
            RowShape::OneLine
        } else {
            RowShape::BlocksBelow
        }
    }

    fn high(self) -> f32 {
        match self {
            RowShape::OneLine => theme::TICKET_ROW,
            RowShape::BlocksBelow => theme::TICKET_ROW + theme::SUB_ROW,
        }
    }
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
        let blocks = Self::blocks(q);
        let shape = RowShape::of(ui, q, &blocks, has_note);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), shape.high()),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, q.title.as_str()));
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let cy = rect.top() + theme::TICKET_ROW / 2.0;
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
            far_right - NOTE_COLUMN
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
        let ink = if q.kind == "blocks" { t.amber } else { t.faint };
        let right = cell.left() - theme::WIDE_GAP;
        let left = rect.left() + theme::PAD + theme::TREE_STEP;
        let font = || theme::regular(theme::BODY);
        let title_right = match shape {
            RowShape::OneLine => {
                let words = ui.painter().layout_no_wrap(blocks, font(), ink);
                let at = Pos2::new(right - words.size().x, cy - words.size().y / 2.0);
                ui.painter().galley(at, words, ink);
                at.x - theme::WIDE_GAP
            }
            RowShape::BlocksBelow => {
                let line = Rect::from_min_max(
                    Pos2::new(left, rect.top() + theme::TICKET_ROW),
                    Pos2::new(rect.right() - theme::PAD, rect.bottom()),
                );
                Self::blocks_line(ui, line, q, &blocks, ink);
                right
            }
        };
        let key = ui.painter().layout_no_wrap(q.key.clone(), font(), t.muted);
        let title_left = left + key.size().x + theme::WIDE_GAP;
        ui.painter()
            .galley(Pos2::new(left, cy - key.size().y / 2.0), key, t.muted);
        let room = (title_right - title_left).max(0.0);
        let title = widgets::truncated(ui, &q.title, font(), t.text, room);
        if title.elided {
            widgets::tooltip(response, &q.title);
        }
        ui.painter().galley(
            Pos2::new(title_left, cy - title.size().y / 2.0),
            title,
            t.text,
        );
        action
    }

    fn blocks_line(ui: &Ui, line: Rect, q: &OtherQuestion, blocks: &str, ink: Color32) {
        let font = theme::regular(theme::BODY);
        let words = widgets::truncated(ui, blocks, font, ink, line.width());
        if words.elided {
            let id = ui.make_persistent_id(("question-blocks", &q.key, &q.id));
            widgets::tooltip(ui.interact(line, id, Sense::hover()), blocks);
        }
        let at = Pos2::new(line.left(), line.center().y - words.size().y / 2.0);
        ui.painter().galley(at, words, ink);
    }
}
