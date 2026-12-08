use crate::chatstate::ChatUse;
use crate::folds::Folds;
use crate::rowactions::Show;
use crate::tickets::OtherQuestion;
use eframe::egui::{self, Pos2, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo};
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

const NOTE: &str = "Note";

pub struct QuestionsBand<'a> {
    pub questions: &'a [OtherQuestion],
    pub folds: &'a mut Folds,
}

impl QuestionsBand<'_> {
    pub fn show(&mut self, ui: &mut Ui) -> Option<Show> {
        if self.questions.is_empty() || !self.fold_open(ui) {
            return None;
        }
        let mut shown = None;
        for question in self.questions {
            if Self::row(ui, question) {
                let using = ChatUse::question(&question.key, &question.id);
                shown = Some(Show::Chat(using));
            }
        }
        shown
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
        if q.kind == "note" || q.blocks.is_empty() {
            NOTE.to_string()
        } else {
            format!("Blocks {}", q.blocks)
        }
    }

    fn row(ui: &mut Ui, q: &OtherQuestion) -> bool {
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
        let cell = Rect::from_center_size(
            Pos2::new(rect.right() - theme::PAD - theme::ICON_BUTTON.x / 2.0, cy),
            theme::ICON_BUTTON,
        );
        let chat = ChatButton {
            about: &q.title,
            words: false,
            unread: false,
        };
        let mut slot = ui.new_child(UiBuilder::new().max_rect(cell));
        let pressed = chat.show(&mut slot).clicked();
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
        pressed
    }
}
