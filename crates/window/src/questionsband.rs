use crate::chatstate::ChatUse;
use crate::rowactions::Show;
use crate::tickets::OtherQuestion;
use eframe::egui::{
    self, text::LayoutJob, Frame, Margin, Pos2, Rect, Role, Sense, Stroke, TextFormat, Ui,
    UiBuilder, WidgetInfo,
};
use prw_ui::chatbutton::ChatButton;
use prw_ui::theme;
use prw_ui::widgets;

const NOTE: &str = "Note";

pub struct QuestionsBand<'a> {
    pub questions: &'a [OtherQuestion],
}

impl QuestionsBand<'_> {
    pub fn show(&self, ui: &mut Ui) -> Option<Show> {
        if self.questions.is_empty() {
            return None;
        }
        self.head(ui);
        let mut shown = None;
        for question in self.questions {
            if Self::row(ui, question) {
                let using = ChatUse::question(&question.key, &question.id);
                shown = Some(Show::Chat(using));
            }
        }
        shown
    }

    fn head(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let waiting = self.questions.iter().filter(|q| q.answer.is_none()).count();
        Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::COVER_PAD_X, theme::TIGHT_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut job = LayoutJob::default();
                job.append(
                    "Questions",
                    0.0,
                    TextFormat::simple(theme::semibold(theme::BODY), t.text),
                );
                if waiting > 0 {
                    job.append(
                        &format!(" {waiting}"),
                        0.0,
                        TextFormat::simple(theme::regular(theme::BODY), t.muted),
                    );
                }
                ui.add(egui::Label::new(job).wrap());
            });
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
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::ROW), Sense::hover());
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
        let pressed = ui
            .scope_builder(UiBuilder::new().max_rect(cell), |ui| {
                chat.show(ui).clicked()
            })
            .inner;
        let blocks = Self::blocks(q);
        let ink = if q.kind == "blocks" { t.amber } else { t.faint };
        let words = ui
            .painter()
            .layout_no_wrap(blocks, theme::regular(theme::BODY), ink);
        let right = cell.left() - theme::WIDE_GAP;
        let at = Pos2::new(right - words.size().x, cy - words.size().y / 2.0);
        ui.painter().galley(at, words, ink);
        let left = rect.left() + theme::PAD;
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
