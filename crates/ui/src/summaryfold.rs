use crate::theme;
use crate::widgets::{caret, truncated};
use egui::{
    text::LayoutJob, Color32, Pos2, Response, Role, Sense, Stroke, TextFormat, Ui, WidgetInfo,
};

pub fn summary_fold(
    ui: &mut Ui,
    title: &str,
    count: &str,
    hint: &str,
    open: &mut bool,
) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::HEAD_ROW),
        Sense::click(),
    );
    if response.clicked() {
        *open = !*open;
    }
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, title));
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
    if !hint.is_empty() && right_edge > x {
        let max_hint = ((right_edge - x) * 0.55).max(theme::NO_GAP);
        let hint_galley = truncated(ui, hint, theme::regular(theme::SUB_TEXT), t.muted, max_hint);
        let hx = (right_edge - hint_galley.size().x).max(x);
        ui.painter().galley(
            Pos2::new(hx, rect.center().y - hint_galley.size().y / 2.0),
            hint_galley,
            t.muted,
        );
        left_limit = (hx - theme::WIDE_GAP).max(x);
    }
    let left_room = (left_limit - x).max(theme::NO_GAP);
    let galley = left_galley(ui, title, count, t.text, t.faint, t.muted, left_room);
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

fn left_galley(
    ui: &Ui,
    title: &str,
    count: &str,
    text_colour: Color32,
    faint_colour: Color32,
    muted_colour: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::default();
    job.append(
        title,
        theme::NO_GAP,
        TextFormat::simple(theme::semibold(theme::BODY), text_colour),
    );
    if !count.is_empty() {
        job.append(
            " \u{b7} ",
            theme::NO_GAP,
            TextFormat::simple(theme::regular(theme::BODY), faint_colour),
        );
        job.append(
            count,
            theme::NO_GAP,
            TextFormat::simple(theme::regular(theme::BODY), muted_colour),
        );
    }
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}
