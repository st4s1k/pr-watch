use crate::theme;
use crate::widgets::{caret, truncated};
use egui::{text::LayoutJob, Pos2, Response, Role, Sense, Stroke, TextFormat, Ui, WidgetInfo};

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
        let x = rect.left() + theme::PAD + theme::CARET + theme::TIGHT_GAP;
        let right_edge = rect.right() - theme::PAD;
        let mut left_limit = right_edge;
        if !self.hint.is_empty() && right_edge > x {
            let max_hint = ((right_edge - x) * 0.55).max(theme::NO_GAP);
            let hint_galley = truncated(
                ui,
                self.hint,
                theme::regular(theme::SUB_TEXT),
                t.muted,
                max_hint,
            );
            let hx = (right_edge - hint_galley.size().x).max(x);
            ui.painter().galley(
                Pos2::new(hx, rect.center().y - hint_galley.size().y / 2.0),
                hint_galley,
                t.muted,
            );
            left_limit = (hx - theme::WIDE_GAP).max(x);
        }
        let left_room = (left_limit - x).max(theme::NO_GAP);
        let galley = self.left_galley(ui, t, left_room);
        ui.painter().galley(
            Pos2::new(x, rect.center().y - galley.size().y / 2.0),
            galley,
            t.text,
        );
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        response
    }

    fn left_galley(&self, ui: &Ui, t: &theme::Palette, width: f32) -> std::sync::Arc<egui::Galley> {
        let mut job = LayoutJob::default();
        job.append(
            self.title,
            theme::NO_GAP,
            TextFormat::simple(theme::semibold(theme::BODY), t.text),
        );
        if !self.count.is_empty() {
            job.append(
                " \u{b7} ",
                theme::NO_GAP,
                TextFormat::simple(theme::regular(theme::BODY), t.faint),
            );
            job.append(
                self.count,
                theme::NO_GAP,
                TextFormat::simple(theme::regular(theme::BODY), t.muted),
            );
        }
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.painter().layout_job(job)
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
