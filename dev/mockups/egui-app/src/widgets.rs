// The small parts every pane shares: a fold arrow, a row's dot, the switch, the chips and buttons. Each is painted by
// hand because egui has no widget with that look; each takes its colours and sizes from theme.rs.
use crate::data::Mark;
use crate::fonts;
use crate::icons::Icon;
use crate::theme::{self, Tone};
use eframe::egui::{
    self, Align2, Color32, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo,
};

/// A fold arrow centred on `c`: down when open, right when closed
pub fn caret(ui: &Ui, c: Pos2, open: bool) {
    let pts = if open {
        [
            c + egui::vec2(-3.5, -1.5),
            c + egui::vec2(0.0, 2.0),
            c + egui::vec2(3.5, -1.5),
        ]
    } else {
        [
            c + egui::vec2(-1.5, -3.5),
            c + egui::vec2(2.0, 0.0),
            c + egui::vec2(-1.5, 3.5),
        ]
    };
    ui.painter()
        .add(Shape::line(pts.to_vec(), Stroke::new(1.4, theme::MUTED)));
}

/// A row's dot, centred on `c`
pub fn mark(ui: &Ui, c: Pos2, mark: Mark) {
    let p = ui.painter();
    match mark {
        Mark::Ring(tone) => {
            let colour = tone.colour();
            p.circle_filled(c, 6.5, colour.gamma_multiply(0.28));
            p.circle_filled(c, 4.0, colour);
        }
        Mark::Diamond => {
            let r = 4.8;
            let pts = vec![
                c + egui::vec2(0.0, -r),
                c + egui::vec2(r, 0.0),
                c + egui::vec2(0.0, r),
                c + egui::vec2(-r, 0.0),
            ];
            p.add(Shape::convex_polygon(pts, theme::RED, Stroke::NONE));
        }
        Mark::Hollow => {
            p.circle_stroke(c, 3.8, Stroke::new(1.3, theme::MUTED));
        }
    }
}

/// A small filled dot, as the status bar's
pub fn dot(ui: &Ui, c: Pos2, colour: Color32) {
    ui.painter().circle_filled(c, 3.5, colour);
}

/// A count in a small box ("2" by All repos, the badge on the icon bar)
pub fn badge(ui: &Ui, rect: Rect, text: &str, tone: Tone) {
    let (fill, ink) = match tone {
        Tone::Red => (theme::RED, theme::CHROME),
        _ => (theme::AMBER.gamma_multiply(0.22), theme::AMBER),
    };
    ui.painter().rect_filled(rect, theme::corner(), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        fonts::semibold(11.0),
        ink,
    );
}

/// The on/off switch: a track and a knob. `label` is its accessible name.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(28.0, 16.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let on_now = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on_now, label));
    let t = ui.ctx().animate_bool_with_time(response.id, on_now, 0.1);
    let track = theme::RAISED.lerp_to_gamma(theme::GREEN, t);
    ui.painter().rect_filled(rect, 8.0, track);
    let knob_x = egui::lerp(rect.left() + 8.0..=rect.right() - 8.0, t);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 6.0, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A button that is only an icon, 28 x 24, lit while `on` or under the pointer. `name` is its tooltip and its name.
pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(28.0, 24.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if on || response.hovered() {
        ui.painter().rect_filled(
            rect,
            theme::corner(),
            if on { theme::RAISED } else { theme::HOVER },
        );
    }
    let colour = if on { theme::TEXT } else { theme::MUTED };
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON)),
        colour,
    );
    response.on_hover_text(name)
}

/// A pill-shaped chip in `rect`, as the "Stages" chip: blue words on a blue wash
pub fn chip(ui: &mut Ui, rect: Rect, text: &str) -> Response {
    let response = ui.interact(rect, ui.next_auto_id(), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    let fill = if response.hovered() {
        theme::BLUE_EDGE
    } else {
        theme::BLUE_WASH
    };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        Stroke::new(1.0, theme::BLUE_EDGE),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        fonts::regular(12.0),
        theme::BLUE,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Blue words that act: "Skip", "Open on GitHub" (with the arrow out when `external`)
pub fn link(ui: &mut Ui, text: &str, external: bool) -> Response {
    let font = fonts::regular(theme::BODY);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, theme::BLUE);
    let icon_w = if external { 17.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + icon_w, theme::ROW),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, text));
    let colour = if response.hovered() {
        theme::TEXT
    } else {
        theme::BLUE
    };
    ui.painter().galley(
        Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        colour,
    );
    if external {
        let icon = Rect::from_center_size(
            Pos2::new(rect.right() - 6.0, rect.center().y - 1.0),
            egui::Vec2::splat(12.0),
        );
        Icon::External.paint(ui, icon, colour);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A group's header: arrow, name, count, an optional note. Clicking it folds. Returns whether it is open.
pub fn fold_header(ui: &mut Ui, title: &str, count: &str, note: &str, open: &mut bool) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::HEAD_ROW),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, *open, title));
    if response.clicked() {
        *open = !*open;
    }
    let p = ui.painter();
    p.rect_filled(
        rect,
        0.0,
        if response.hovered() {
            theme::HOVER
        } else {
            theme::HEAD
        },
    );
    p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme::EDGE));
    caret(
        ui,
        Pos2::new(
            rect.left() + theme::PAD + theme::CARET / 2.0,
            rect.center().y,
        ),
        *open,
    );
    let x = rect.left() + theme::PAD + theme::CARET + 2.0;
    let name = ui.painter().text(
        Pos2::new(x, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        fonts::semibold(theme::BODY),
        theme::TEXT,
    );
    let count_x = name.right() + 8.0;
    let n = ui.painter().text(
        Pos2::new(count_x, rect.center().y),
        Align2::LEFT_CENTER,
        count,
        fonts::regular(theme::BODY),
        theme::MUTED,
    );
    if !note.is_empty() {
        ui.painter().text(
            Pos2::new(n.right() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            note,
            fonts::regular(theme::BODY),
            theme::FAINT,
        );
    }
}

/// One line of text that ends with "…" at `width` instead of running past it
pub fn truncated(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    colour: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(font, colour),
    );
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

/// Text you can select and copy, cut with "…" at the end of its box
pub fn selectable(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(true).truncate()
}

/// The findings of a PR: a dot, the words (selectable), the file at the right
pub fn findings(ui: &mut Ui, findings: &[crate::data::Finding], indent: f32) {
    for finding in findings {
        ui.horizontal(|ui| {
            ui.set_height(20.0);
            ui.add_space(indent);
            let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 20.0), Sense::hover());
            dot(ui, dot_rect.center(), finding.tone.colour());
            egui::containers::Sides::new()
                .shrink_left()
                .truncate()
                .show(
                    ui,
                    |ui| {
                        ui.add(selectable(finding.text));
                    },
                    |ui| {
                        ui.add_space(theme::PAD);
                        ui.add(selectable(
                            egui::RichText::new(finding.place).color(theme::MUTED),
                        ));
                    },
                );
        });
    }
}
