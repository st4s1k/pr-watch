use crate::theme;
use crate::widgets::{caret, tooltip, truncated};
use egui::{
    text::LayoutJob, Galley, Pos2, Response, Role, Sense, Stroke, TextFormat, Ui, UiBuilder,
    WidgetInfo,
};
use std::sync::Arc;

const BODY_LEFT: f32 = theme::PAD + theme::CARET + theme::TIGHT_GAP;
const HINT_LEAST: f32 = 0.2;

pub struct SummaryFold<'a> {
    pub title: &'a str,
    pub count: &'a str,
    pub hint: &'a str,
}

impl SummaryFold<'_> {
    pub fn show(self, ui: &mut Ui, open: &mut bool) -> Response {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), theme::HEAD_ROW),
            Sense::click(),
        );
        if response.clicked() {
            *open = !*open;
        }
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, self.title));
        if response.hovered() || theme::forced_hover(ui.ctx()) {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
        }
        caret(
            ui,
            Pos2::new(
                rect.left() + theme::PAD + theme::CARET / 2.0,
                rect.center().y,
            ),
            *open,
        );
        let x = rect.left() + BODY_LEFT;
        let room = (rect.right() - theme::PAD - x).max(theme::NO_GAP);
        let count = self.count_galley(ui, t);
        let count_w = count.size().x;
        let title = |width| {
            let font = theme::semibold(theme::BODY);
            truncated(ui, self.title, font, t.text, width - count_w)
        };
        let whole = title(room);
        let hint = truncated(
            ui,
            self.hint,
            theme::regular(theme::SUB_TEXT),
            t.muted,
            (room - whole.size().x - count_w - theme::WIDE_GAP).max(room * HINT_LEAST),
        );
        let title = if self.hint.is_empty() {
            whole
        } else {
            title(room - hint.size().x - theme::WIDE_GAP)
        };
        let cut: Vec<&str> = [(&title, self.title), (&hint, self.hint)]
            .into_iter()
            .filter(|(galley, _)| galley.elided)
            .map(|(_, words)| words)
            .collect();
        let response = tooltip(response, &cut.join("\n"));
        let count_x = x + title.size().x;
        let hint_x = rect.right() - theme::PAD - hint.size().x;
        for (left, galley) in [(x, title), (count_x, count), (hint_x, hint)] {
            if !galley.text().is_empty() {
                let at = Pos2::new(left, rect.center().y - galley.size().y / 2.0);
                ui.painter().galley(at, galley, t.text);
            }
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        response
    }

    fn count_galley(&self, ui: &Ui, t: &theme::Palette) -> Arc<Galley> {
        let mut job = LayoutJob::default();
        if !self.count.is_empty() {
            for (words, ink) in [(" \u{b7} ", t.faint), (self.count, t.muted)] {
                let format = TextFormat::simple(theme::regular(theme::BODY), ink);
                job.append(words, theme::NO_GAP, format);
            }
        }
        ui.painter().layout_job(job)
    }

    pub fn body<R>(ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> R) -> R {
        let hair = Stroke::new(theme::KIT_STROKE, theme::tokens(ui.ctx()).hair);
        ui.add_space(theme::ROW_GAP);
        let mut room = ui.available_rect_before_wrap();
        let line_x = room.left() + theme::PAD + theme::CARET / 2.0;
        room.min.x += BODY_LEFT;
        let drawn = ui.scope_builder(UiBuilder::new().max_rect(room), draw);
        let held = drawn.response.rect;
        ui.painter().vline(line_x, held.y_range(), hair);
        ui.add_space(theme::SECTION_GAP);
        drawn.inner
    }
}

pub fn summary_fold(
    ui: &mut Ui,
    title: &str,
    count: &str,
    hint: &str,
    open: &mut bool,
) -> Response {
    SummaryFold { title, count, hint }.show(ui, open)
}
