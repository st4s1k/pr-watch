use crate::controls;
use crate::icons::Icon;
use crate::theme::{self, Palette, Tone};
use egui::{
    self, Align2, Color32, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ring(Tone),
    Diamond,
    Hollow,
}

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
    ui.painter().add(Shape::line(
        pts.to_vec(),
        Stroke::new(1.4, ui.visuals().weak_text_color()),
    ));
}

pub fn mark(ui: &Ui, c: Pos2, mark: Mark) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter();
    match mark {
        Mark::Ring(tone) => {
            let colour = tone.colour(t);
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
            p.add(Shape::convex_polygon(pts, t.red, Stroke::NONE));
        }
        Mark::Hollow => {
            p.circle_stroke(c, 3.8, Stroke::new(1.3, t.muted));
        }
    }
}

pub fn dot(ui: &Ui, c: Pos2, colour: Color32) {
    ui.painter().circle_filled(c, 3.5, colour);
}

fn badge_colours(t: &Palette, tone: Tone) -> (Color32, Color32) {
    match tone {
        Tone::Red => (t.red, theme::ink_on(t.red)),
        Tone::Muted => (t.raised, t.muted),
        Tone::Plain | Tone::Blue | Tone::Amber | Tone::Green => {
            (t.amber.gamma_multiply(0.22), t.amber)
        }
    }
}

pub fn badge(ui: &Ui, rect: Rect, text: &str, tone: Tone) {
    let t = theme::tokens(ui.ctx());
    let (fill, ink) = badge_colours(t, tone);
    ui.painter().rect_filled(rect, theme::corner(), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::semibold(theme::BADGE_TEXT),
        ink,
    );
}

pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(28.0, 16.0), sense);
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let on_now = *on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on_now, label));
    let slide = ui.ctx().animate_bool_with_time(response.id, on_now, 0.1);
    let track = if enabled {
        t.raised.lerp_to_gamma(t.green, slide)
    } else {
        t.raised.gamma_multiply(0.55)
    };
    let knob = if enabled { t.knob } else { t.dim };
    ui.painter().rect_filled(rect, 8.0, track);
    let knob_x = egui::lerp(rect.left() + 8.0..=rect.right() - 8.0, slide);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 6.0, knob);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn icon_button(ui: &mut Ui, icon: Icon, name: &str, on: bool) -> Response {
    icon_button_tip(ui, icon, name, name, on)
}

pub fn icon_button_tip(ui: &mut Ui, icon: Icon, name: &str, tip: &str, on: bool) -> Response {
    icon_button_sized(ui, icon, name, tip, theme::ICON_BUTTON, on)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    tip: &str,
    size: egui::Vec2,
    on: bool,
) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    if on || hovered {
        let fill = if on {
            ui.visuals().widgets.open.bg_fill
        } else {
            ui.visuals().widgets.hovered.bg_fill
        };
        ui.painter().rect_filled(rect, theme::corner(), fill);
    }
    let colour = if on {
        ui.visuals().override_text_color.unwrap_or(t.text)
    } else {
        ui.visuals().weak_text_color()
    };
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON)),
        colour,
    );
    response.on_hover_text(tip)
}

pub fn icon_button_ready(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    tip: &str,
    size: egui::Vec2,
    ready: bool,
) -> Response {
    let t = theme::tokens(ui.ctx());
    let sense = if ready {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ready, name));
    let hovered = ready && (response.hovered() || theme::forced_hover(ui.ctx()));
    if hovered {
        ui.painter().rect_filled(rect, theme::corner(), t.hover);
    }
    let colour = if ready { t.text } else { t.faint };
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON)),
        colour,
    );
    response.on_hover_text(tip)
}

pub fn chip(ui: &mut Ui, rect: Rect, text: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    let fill = if hovered { t.blue_edge } else { t.blue_wash };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        Stroke::new(1.0, t.blue_edge),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::regular(12.0),
        t.blue,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn main_button(ui: &mut Ui, words: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let ink = if enabled { t.on_green } else { t.dim };
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_owned(), theme::semibold(theme::BODY), ink);
    let size = egui::vec2(
        galley.size().x + theme::SMALL_GAP * 2.0,
        theme::CONTROL_HIGH - theme::TIGHT_GAP * 2.0,
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let fill = match (enabled, hovered) {
        (false, _) => t.raised.gamma_multiply(0.55),
        (true, true) => t.green.lerp_to_gamma(t.text, 0.2),
        (true, false) => t.green,
    };
    ui.painter().rect_filled(rect, theme::corner(), fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::corner(),
            Stroke::new(theme::KIT_STROKE, t.text),
            egui::StrokeKind::Inside,
        );
    }
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, ink);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn link(ui: &mut Ui, text: &str, external: bool) -> Response {
    words(ui, text, external, Tone::Blue)
}

pub fn stop_link(ui: &mut Ui, text: &str) -> Response {
    words(ui, text, false, Tone::Red)
}

fn words(ui: &mut Ui, text: &str, external: bool, tone: Tone) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let font = theme::regular(theme::BODY);
    let base = if enabled { tone.colour(t) } else { t.dim };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), base);
    let icon_w = if external { 17.0 } else { 0.0 };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(galley.size().x + icon_w, theme::ROW), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, enabled, text));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let colour = if hovered { t.text } else { base };
    let galley = if hovered {
        ui.painter().layout_no_wrap(text.to_owned(), font, colour)
    } else {
        galley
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
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

#[derive(Clone, Copy, Default)]
pub struct FoldNote<'a> {
    pub lead: &'a str,
    pub warm: bool,
    pub rest: &'a str,
    pub room: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadRects {
    pub row: Rect,
    pub room: Rect,
}

pub fn story_band(ui: &Ui, rect: Rect, hovered: bool) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter();
    p.rect_filled(
        rect,
        theme::NO_GAP,
        if hovered {
            t.hovered_fill
        } else {
            t.story_band
        },
    );
    let stroke = Stroke::new(theme::KIT_STROKE, t.hair);
    p.hline(rect.x_range(), rect.top(), stroke);
    p.hline(rect.x_range(), rect.bottom(), stroke);
}

pub fn fold_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) -> Rect {
    header_row(ui, title, count, note, link, open, false).room
}

pub fn story_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) -> HeadRects {
    header_row(ui, title, count, note, link, open, true)
}

fn header_row(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
    story: bool,
) -> HeadRects {
    let t = theme::tokens(ui.ctx());
    let high = if story {
        theme::STORY_HEAD
    } else {
        theme::HEAD_ROW
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, title));
    if response.clicked() {
        *open = !*open;
    }
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    if story {
        story_band(ui, rect, hovered);
    } else {
        let p = ui.painter();
        p.rect_filled(rect, 0.0, if hovered { t.hover } else { t.head });
        p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, t.edge));
    }
    caret(
        ui,
        Pos2::new(
            rect.left() + theme::PAD + theme::CARET / 2.0,
            rect.center().y,
        ),
        *open,
    );
    let x = rect.left() + theme::PAD + theme::CARET + 2.0;
    let kept = Rect::from_min_max(Pos2::new(rect.right() - note.room, rect.top()), rect.max);
    let mut right = kept.left() - theme::PAD;
    if let Some((words, url)) = link {
        right -= head_link(ui, rect, right, words, url) + theme::PAD;
    }
    let meta = head_meta(ui, count, &note, (right - x).max(0.0));
    let name_room = (right - x - meta.size().x - theme::PAD).max(0.0);
    let name = truncated(ui, title, theme::semibold(theme::BODY), t.text, name_room);
    let at = |galley: &std::sync::Arc<egui::Galley>, left: f32| {
        Pos2::new(left, rect.center().y - galley.size().y / 2.0)
    };
    let meta_x = x + name.size().x + theme::PAD;
    ui.painter().galley(at(&name, x), name, t.text);
    ui.painter().galley(at(&meta, meta_x), meta, t.muted);
    HeadRects {
        row: rect,
        room: kept,
    }
}

fn head_meta(ui: &Ui, count: &str, note: &FoldNote, width: f32) -> std::sync::Arc<egui::Galley> {
    let t = theme::tokens(ui.ctx());
    let format = |colour| egui::TextFormat::simple(theme::regular(theme::BODY), colour);
    let mut job = egui::text::LayoutJob::default();
    job.append(count, 0.0, format(t.muted));
    if !note.lead.is_empty() {
        let lead = if note.warm { t.amber } else { t.faint };
        job.append(&format!("{} ", note.lead), theme::PAD, format(lead));
    }
    if !note.rest.is_empty() {
        let gap = if note.lead.is_empty() {
            theme::PAD
        } else {
            0.0
        };
        job.append(note.rest, gap, format(t.faint));
    }
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

fn head_link(ui: &mut Ui, head: Rect, right: f32, words: &str, url: &str) -> f32 {
    let t = theme::tokens(ui.ctx());
    let size = ui
        .painter()
        .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), t.blue)
        .size();
    let at = Pos2::new(right - size.x, head.center().y - size.y / 2.0);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(at, size))
            .id_salt(("head-link", words, url)),
    );
    child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    controls::web_link(&mut child, words, url);
    size.x
}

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

pub fn selectable(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(true).truncate()
}

pub fn pending(ui: &mut Ui, waits: bool, draw: impl FnOnce(&mut Ui) -> Response) -> Response {
    let response = ui
        .scope(|ui| {
            if waits {
                ui.set_opacity(theme::BUSY_OPACITY);
            }
            draw(ui)
        })
        .inner;
    if waits {
        ui.ctx()
            .accesskit_node_builder(response.id, egui::accesskit::Node::set_busy);
    }
    response
}

pub fn refused(ui: &mut Ui, reason: &str) {
    let t = theme::tokens(ui.ctx());
    ui.label(egui::RichText::new(reason).color(t.red));
}
