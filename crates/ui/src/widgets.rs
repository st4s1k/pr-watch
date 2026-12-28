use crate::controls;
use crate::icons::Icon;
use crate::parts;
pub use crate::summaryfold::summary_fold;
use crate::theme::{self, Palette, Tone};
use egui::{
    self, Align2, Color32, Id, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo,
};
use std::f32::consts::FRAC_PI_2;

const ARC: u8 = 5;
const BUSY_FADE: &str = "prw-busy-fade";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Ring(Tone),
    Diamond,
    Hollow,
}

pub fn caret(ui: &Ui, c: Pos2, open: bool) {
    caret_coloured(ui, c, open, ui.visuals().weak_text_color());
}

pub fn caret_coloured(ui: &Ui, c: Pos2, open: bool, colour: Color32) {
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
        .add(Shape::line(pts.to_vec(), Stroke::new(1.4, colour)));
}

pub fn mark(ui: &Ui, c: Pos2, mark: Mark) {
    paint_mark(ui, c, mark, false);
}

pub fn raw_mark(ui: &Ui, c: Pos2, mark: Mark) {
    paint_mark(ui, c, mark, true);
}

fn paint_mark(ui: &Ui, c: Pos2, mark: Mark, raw: bool) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter();
    match mark {
        Mark::Ring(tone) => {
            let colour = if raw {
                tone.colour(t)
            } else {
                t.mark(tone.colour(t))
            };
            if t.shapes.dot_halo {
                p.circle_filled(c, 6.5, colour.gamma_multiply(0.28));
                p.circle_filled(c, 4.0, colour);
            } else {
                p.circle_filled(c, theme::MARK_FULL_R, colour);
            }
        }
        Mark::Diamond => {
            let r = 4.8;
            let pts = vec![
                c + egui::vec2(0.0, -r),
                c + egui::vec2(r, 0.0),
                c + egui::vec2(0.0, r),
                c + egui::vec2(-r, 0.0),
            ];
            let colour = if raw { t.red } else { t.red_mark };
            p.add(Shape::convex_polygon(pts, colour, Stroke::NONE));
        }
        Mark::Hollow => {
            if t.shapes.dot_halo {
                p.circle_stroke(c, 3.8, Stroke::new(1.3, t.muted));
            } else {
                p.circle_stroke(c, theme::MARK_HOLLOW_R, Stroke::new(1.3, t.text));
            }
        }
    }
}

pub fn rounded_path(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (rect.right_top() + egui::vec2(-r, r), -FRAC_PI_2),
        (rect.right_bottom() + egui::vec2(-r, -r), 0.0),
        (rect.left_bottom() + egui::vec2(r, -r), FRAC_PI_2),
        (rect.left_top() + egui::vec2(r, r), 2.0 * FRAC_PI_2),
    ];
    let mut points = Vec::new();
    for (centre, from) in corners {
        for step in 0..=ARC {
            let angle = from + FRAC_PI_2 * f32::from(step) / f32::from(ARC);
            points.push(centre + egui::vec2(angle.cos(), angle.sin()) * r);
        }
    }
    points.push(points[0]);
    points
}

pub fn chosen(ui: &Ui, on: bool, response: Response) -> Response {
    let t = theme::tokens(ui.ctx());
    if on && t.shapes.chosen_mark == theme::ChosenMark::TopLine {
        let r = response.rect;
        let top = Rect::from_min_size(r.min, egui::vec2(r.width(), theme::CHOSEN_LINE));
        ui.painter().rect_filled(top, theme::NO_GAP, t.brand);
    }
    response
}

pub fn radio_ink(ui: &mut Ui, on: bool) {
    let t = theme::tokens(ui.ctx());
    if on && t.shapes.radio_ink == theme::RadioInk::Brand {
        let w = &mut ui.visuals_mut().widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.fg_stroke.color = t.brand_edge;
        }
    }
}

pub fn picked_shape(t: &Palette, rect: Rect, corner: impl Into<egui::CornerRadius>) -> Shape {
    if t.shapes.picked_row == theme::PickedRow::Bar {
        let bar = Rect::from_min_size(rect.min, egui::vec2(theme::PICKED_BAR, rect.height()));
        return Shape::Vec(vec![
            Shape::rect_filled(rect, theme::NO_GAP, t.selected),
            Shape::rect_filled(bar, theme::NO_GAP, t.brand),
        ]);
    }
    Shape::rect_filled(rect, corner, t.selected)
}

pub fn picked_line(ui: &mut Ui, picked: bool, text: impl Into<egui::WidgetText>) -> Response {
    crate::menurow::MenuRow { picked }.show(ui, text.into())
}

pub fn dot(ui: &Ui, c: Pos2, colour: Color32) {
    raw_dot(ui, c, theme::tokens(ui.ctx()).mark(colour));
}

pub fn raw_dot(ui: &Ui, c: Pos2, colour: Color32) {
    ui.painter().circle_filled(c, 3.5, colour);
}

struct BadgeColours {
    fill: Color32,
    ink: Color32,
    edge: Color32,
}

fn amber_badge_colours(t: &Palette) -> BadgeColours {
    BadgeColours {
        fill: t.pill_ground(t.amber, theme::PILL_WASH),
        ink: t.amber,
        edge: if theme::is_dark(t) {
            t.amber.gamma_multiply(0.65)
        } else {
            t.amber_mark
        },
    }
}

fn badge_colours(t: &Palette, tone: Tone) -> BadgeColours {
    match tone {
        Tone::Red => BadgeColours {
            fill: t.red,
            ink: theme::ink_on(t.red),
            edge: Color32::TRANSPARENT,
        },
        Tone::Muted => BadgeColours {
            fill: t.raised,
            ink: t.muted,
            edge: t.raised_edge,
        },
        Tone::Amber => amber_badge_colours(t),
        Tone::Plain | Tone::Blue | Tone::Green | Tone::Violet | Tone::Teal => {
            if t.shapes.chip_style == theme::ChipStyle::Solid {
                return BadgeColours {
                    fill: t.chip_fill,
                    ink: t.text,
                    edge: t.chip_fill,
                };
            }
            amber_badge_colours(t)
        }
    }
}

pub fn badge_width(ui: &Ui, text: &str) -> f32 {
    let width = parts::text_width(ui.ctx(), text, theme::semibold(theme::BADGE_TEXT));
    (width + theme::BADGE_PAD_X).max(theme::BADGE_SIDE)
}

pub fn badge(ui: &Ui, rect: Rect, text: &str, tone: Tone) {
    badge_on(ui.painter(), ui.ctx(), rect, text, tone);
}

pub fn badge_on(painter: &egui::Painter, ctx: &egui::Context, rect: Rect, text: &str, tone: Tone) {
    let t = theme::tokens(ctx);
    let colours = badge_colours(t, tone);
    let stroke = if colours.edge == Color32::TRANSPARENT {
        Stroke::NONE
    } else {
        Stroke::new(1.0, colours.edge)
    };
    painter.rect(
        rect,
        theme::corner(),
        colours.fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::semibold(theme::BADGE_TEXT),
        colours.ink,
    );
}

pub(crate) struct DisabledLook {
    pub(crate) fill: Color32,
    pub(crate) edge: Color32,
    pub(crate) ink: Color32,
}

pub(crate) fn disabled_look(t: &Palette) -> DisabledLook {
    DisabledLook {
        fill: Color32::TRANSPARENT,
        edge: t.edge,
        ink: t.dim,
    }
}

pub(crate) fn solid_when_disabled<R>(ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let faded = ui.opacity();
    if !ui.is_enabled() {
        let marked = ui
            .ctx()
            .data(|data| data.get_temp::<Id>(Id::unique(BUSY_FADE)));
        let busy = marked.is_some_and(|id| ui.stack().iter().any(|at| at.unique_id == id));
        ui.set_opacity(if busy { theme::BUSY_OPACITY } else { 1.0 });
    }
    let drawn = draw(ui);
    ui.set_opacity(faded);
    drawn
}

pub fn focus_ring(ui: &Ui, rect: Rect, radius: impl Into<egui::CornerRadius>) {
    let t = theme::tokens(ui.ctx());
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(theme::KIT_STROKE, t.focus),
        egui::StrokeKind::Outside,
    );
}

pub fn focus_if(ui: &Ui, res: &Response, rect: Rect, radius: impl Into<egui::CornerRadius>) {
    if ui.is_enabled() && res.has_focus() {
        focus_ring(ui, rect, radius);
    }
}

pub fn info_icon(ui: &mut Ui, name: &str, more: &str) {
    if more.is_empty() {
        return;
    }
    let t = theme::tokens(ui.ctx());
    let (rect, res) = ui.allocate_exact_size(egui::Vec2::splat(theme::ICON), Sense::click());
    let focused = res.has_focus();
    let hovered = res.hovered() || focused || theme::forced_hover(ui.ctx());
    if hovered {
        ui.painter().rect_filled(rect, theme::corner(), t.hover);
    }
    let ink = if hovered { t.text } else { t.muted };
    Icon::Info.paint(ui, rect, ink);
    if focused {
        focus_ring(ui, rect, theme::corner());
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            res.id.with("tip"),
            egui::PopupAnchor::from(&res),
        )
        .show(|ui| {
            ui.label(more);
        });
    }
    res.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("More about {name}")));
    ui.ctx()
        .accesskit_node_builder(res.id, |node| node.set_description(more));
    let _ = tooltip(res, more);
}

pub const SWITCH_WIDTH: f32 = 28.0;

pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    switch_with(ui, on, label, false)
}

pub fn switch_on_chrome(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    switch_with(ui, on, label, true)
}

fn switch_with(ui: &mut Ui, on: &mut bool, label: &str, on_chrome: bool) -> Response {
    solid_when_disabled(ui, |ui| paint_switch(ui, on, label, on_chrome))
}

fn paint_switch(ui: &mut Ui, on: &mut bool, label: &str, on_chrome: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(SWITCH_WIDTH, 16.0), sense);
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let on_now = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, on_now, label));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let slide = ui.ctx().animate_bool_with_time(response.id, on_now, 0.1);
    let on_fill = if on_chrome {
        t.on_chrome_tone(Tone::Green)
    } else {
        t.brand_edge
    };
    let off_fill = if on_chrome { t.chrome_active } else { t.face };
    let off_edge = if on_chrome {
        t.on_chrome_muted
    } else {
        t.raised_edge
    };
    let hover_edge = if on_chrome { t.on_chrome } else { t.text };
    let off_knob = if on_chrome { t.on_chrome } else { t.muted };
    let on_knob = if !on_chrome && t.shapes.switch_knob == theme::SwitchKnob::White {
        t.knob
    } else {
        theme::ink_on(on_fill)
    };
    let disabled = disabled_look(t);
    let track = if enabled {
        off_fill.lerp_to_gamma(on_fill, slide)
    } else {
        disabled.fill
    };
    let edge = if !enabled {
        disabled.edge
    } else if on_now {
        on_fill
    } else if hovered {
        hover_edge
    } else {
        off_edge
    };
    let knob = if enabled {
        off_knob.lerp_to_gamma(on_knob, slide)
    } else {
        disabled.ink
    };
    ui.painter().rect(
        rect,
        8.0,
        track,
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    let knob_x = egui::lerp(rect.left() + 8.0..=rect.right() - 8.0, slide);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 6.0, knob);
    if enabled && response.has_focus() {
        focus_ring(ui, rect, rect.height() * 0.5);
    }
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
    if ui.is_enabled() && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
    }
    tooltip(response, tip)
}

pub struct ChromeLook {
    pub ink: Color32,
    pub fill: Color32,
    pub edge: Color32,
    pub hover_ink: Color32,
}

pub fn chrome_icon_button(ui: &mut Ui, icon: Icon, name: &str, look: &ChromeLook) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(theme::ICON_BUTTON, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    let (ink, fill, edge) = if hovered {
        (look.hover_ink, t.chrome_hover, look.hover_ink)
    } else {
        (look.ink, look.fill, look.edge)
    };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        Stroke::new(theme::KIT_STROKE, edge),
        egui::StrokeKind::Inside,
    );
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::POWER_ICON)),
        ink,
    );
    if ui.is_enabled() && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
    }
    tooltip(
        response.on_hover_cursor(egui::CursorIcon::PointingHand),
        name,
    )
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
    let colour = if ready { t.text } else { disabled_look(t).ink };
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::ICON)),
        colour,
    );
    if ready && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
    }
    tooltip(response, tip)
}

pub fn chip(ui: &mut Ui, rect: Rect, text: &str) -> Response {
    solid_when_disabled(ui, |ui| paint_chip(ui, rect, text))
}

fn paint_chip(ui: &mut Ui, rect: Rect, text: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let disabled = disabled_look(t);
    let fill = match (enabled, hovered) {
        (false, _) => disabled.fill,
        (true, true) => t.hover,
        (true, false) => t.face,
    };
    let edge = if !enabled {
        disabled.edge
    } else if hovered {
        t.muted
    } else {
        t.raised_edge
    };
    let ink = if enabled { t.text } else { disabled.ink };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        theme::regular(theme::CHIP_TEXT),
        ink,
    );
    if enabled && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn main_button(ui: &mut Ui, words: &str) -> Response {
    main_button_high(ui, words, theme::CONTROL_HIGH)
}

pub fn main_button_high(ui: &mut Ui, words: &str, height: f32) -> Response {
    solid_when_disabled(ui, |ui| paint_main_button(ui, words, height))
}

fn paint_main_button(ui: &mut Ui, words: &str, height: f32) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let disabled = disabled_look(t);
    let ink = if enabled { t.main_ink } else { disabled.ink };
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_owned(), theme::semibold(theme::BODY), ink);
    let size = egui::vec2(galley.size().x + theme::SMALL_GAP * 2.0, height);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, words));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let fill = match (enabled, hovered) {
        (false, _) => disabled.fill,
        (true, true) => t.main_hover,
        (true, false) => t.main_fill,
    };
    let stroke = if !enabled {
        Stroke::new(theme::KIT_STROKE, disabled.edge)
    } else if theme::contrast(fill, t.chrome) < 3.0 {
        Stroke::new(theme::KIT_STROKE, t.on_chrome)
    } else {
        Stroke::NONE
    };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    if enabled && response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(theme::TIGHT_GAP),
            theme::corner(),
            Stroke::new(theme::KIT_STROKE, t.main_ink),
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

pub fn muted_link(ui: &mut Ui, text: &str) -> Response {
    words(ui, text, false, Tone::Muted)
}

pub fn back_link(ui: &mut Ui, label: &str) -> Response {
    link(ui, &format!("\u{2039} {label}"), false)
}

pub fn stop_link(ui: &mut Ui, text: &str) -> Response {
    words(ui, text, false, Tone::Red)
}

fn words(ui: &mut Ui, text: &str, external: bool, tone: Tone) -> Response {
    solid_when_disabled(ui, |ui| paint_words(ui, text, external, tone))
}

pub fn link_words(text: &str, external: bool) -> String {
    if external {
        format!("{text} \u{2197}")
    } else {
        text.to_owned()
    }
}

fn link_galley(
    ui: &Ui,
    text: &str,
    external: bool,
    colour: Color32,
) -> std::sync::Arc<egui::Galley> {
    let format = egui::TextFormat {
        valign: egui::Align::Center,
        ..egui::TextFormat::simple(theme::regular(theme::BODY), colour)
    };
    let mut job = egui::text::LayoutJob::single_section(link_words(text, external), format);
    if ui.layout().main_wrap() {
        job.first_row_min_height = theme::ROW;
    }
    ui.painter().layout_job(job)
}

fn paint_words(ui: &mut Ui, text: &str, external: bool, tone: Tone) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let base = if enabled {
        tone.colour(t)
    } else {
        disabled_look(t).ink
    };
    let galley = link_galley(ui, text, external, base);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(galley.size().x, theme::ROW), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, enabled, text));
    let hovered = enabled && (response.hovered() || theme::forced_hover(ui.ctx()));
    let colour = if hovered { t.text } else { base };
    let galley = if hovered {
        link_galley(ui, text, external, colour)
    } else {
        galley
    };
    let at = ui.layout().align_size_within_rect(galley.size(), rect).min;
    ui.painter().galley(at, galley, colour);
    if enabled && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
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

pub fn head_ground(ui: &Ui, head: Rect, fill: Color32) {
    let mut ground = head;
    if theme::tokens(ui.ctx()).shapes.head_line == theme::HeadLine::Bottom {
        ground.min.y += theme::KIT_STROKE;
    }
    ui.painter().rect_filled(ground, theme::NO_GAP, fill);
}

pub fn story_band(ui: &Ui, rect: Rect, hovered: bool) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter();
    head_ground(ui, rect, if hovered { t.band_hover } else { t.story_band });
    let stroke = Stroke::new(theme::KIT_STROKE, t.hair);
    if t.shapes.head_line == theme::HeadLine::Top {
        p.hline(rect.x_range(), rect.top(), stroke);
    }
    p.hline(rect.x_range(), rect.bottom(), stroke);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeadKind {
    Pane,
    Story,
    Setting,
}

pub fn fold_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) -> Rect {
    header_row(ui, title, count, note, link, open, HeadKind::Pane).room
}

pub fn setting_fold(ui: &mut Ui, title: &str, open: &mut bool) -> Rect {
    header_row(
        ui,
        title,
        "",
        FoldNote::default(),
        None,
        open,
        HeadKind::Setting,
    )
    .room
}

pub fn group_fold(ui: &mut Ui, title: &str, count: &str, note: &str, open: &mut bool) -> Rect {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::GROUP_ROW),
        Sense::click(),
    );
    if response.clicked() {
        *open = !*open;
    }
    let now = *open;
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), now, title));
    if response.hovered() || theme::forced_hover(ui.ctx()) {
        ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
    }
    if ui.is_enabled() && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
    }
    let caret_x = rect.left() + theme::PAD + theme::TREE_STEP;
    caret(
        ui,
        Pos2::new(caret_x + theme::CARET / 2.0, rect.center().y),
        now,
    );
    let x = caret_x + theme::TREE_STEP;
    let format = |font, colour| egui::TextFormat::simple(font, colour);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        title,
        0.0,
        format(theme::semibold(theme::GROUP_TEXT), t.muted),
    );
    for words in [count, note].into_iter().filter(|words| !words.is_empty()) {
        job.append(
            words,
            theme::PAD,
            format(theme::regular(theme::GROUP_TEXT), t.faint),
        );
    }
    job.wrap.max_width = (rect.right() - theme::PAD - x).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    if galley.elided {
        tooltip(response, title);
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y / 2.0),
        galley,
        t.muted,
    );
    if !now {
        ui.painter().hline(
            caret_x..=rect.right(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
    }
    rect
}

pub fn story_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) -> HeadRects {
    header_row(ui, title, count, note, link, open, HeadKind::Story)
}

fn header_row(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
    kind: HeadKind,
) -> HeadRects {
    let t = theme::tokens(ui.ctx());
    let high = if kind == HeadKind::Story {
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
    if kind == HeadKind::Story {
        story_band(ui, rect, hovered);
    } else {
        head_ground(ui, rect, if hovered { t.band_hover } else { t.head });
        let y = if t.shapes.head_line == theme::HeadLine::Bottom {
            rect.bottom()
        } else {
            rect.top()
        };
        ui.painter()
            .hline(rect.x_range(), y, Stroke::new(theme::KIT_STROKE, t.edge));
    }
    if ui.is_enabled() && response.has_focus() {
        focus_ring(ui, rect, theme::corner());
    }
    caret(
        ui,
        Pos2::new(
            rect.left() + theme::PAD + theme::CARET / 2.0,
            rect.center().y,
        ),
        *open,
    );
    let x = rect.left() + theme::HEAD_TEXT;
    let kept = Rect::from_min_max(Pos2::new(rect.right() - note.room, rect.top()), rect.max);
    let mut right = kept.left() - theme::PAD;
    if let Some((words, url)) = link {
        right -= head_link(ui, rect, right, words, url) + theme::PAD;
    }
    let room = (right - x).max(theme::NO_GAP);
    let title_size = if kind == HeadKind::Setting {
        theme::BODY
    } else {
        t.head_size()
    };
    let words = HeadWords { title, count, note }.fit(ui, room, title_size);
    tooltip(response, &words.cut);
    let HeadGalleys { name, meta, .. } = words;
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

struct HeadGalleys {
    name: std::sync::Arc<egui::Galley>,
    meta: std::sync::Arc<egui::Galley>,
    cut: String,
}

#[derive(Clone, Copy)]
struct HeadWords<'a> {
    title: &'a str,
    count: &'a str,
    note: FoldNote<'a>,
}

impl HeadWords<'_> {
    fn fit(self, ui: &Ui, room: f32, title_size: f32) -> HeadGalleys {
        let t = theme::tokens(ui.ctx());
        let name_in = |width| {
            let font = theme::semibold(title_size);
            truncated(ui, self.title, font, t.text, width)
        };
        let beside = |width: f32| {
            if width > theme::NO_GAP {
                width + theme::PAD
            } else {
                theme::NO_GAP
            }
        };
        let whole_meta = self.meta(ui, f32::INFINITY);
        let left_of = |meta_w: f32| room - beside(meta_w);
        let beside_whole = left_of(whole_meta.size().x);
        let name = name_in(beside_whole);
        if !name.elided {
            return HeadGalleys {
                name,
                meta: whole_meta,
                cut: String::new(),
            };
        }
        let mut name = name_in(left_of(self.least_meta(ui).min(whole_meta.size().x)));
        if name.elided {
            name = name_in(beside_whole.max(room / 2.0));
        }
        let meta = self.meta(ui, (room - name.size().x - theme::PAD).max(theme::NO_GAP));
        let cut = cut_words([(&name, self.title), (&meta, &self.whole_meta())]);
        HeadGalleys { name, meta, cut }
    }

    fn least_meta(self, ui: &Ui) -> f32 {
        let note = FoldNote {
            rest: "\u{2026}",
            ..FoldNote::default()
        };
        Self { note, ..self }.meta(ui, f32::INFINITY).size().x
    }

    fn whole_meta(self) -> String {
        [self.count, self.note.lead, self.note.rest]
            .into_iter()
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn meta(self, ui: &Ui, width: f32) -> std::sync::Arc<egui::Galley> {
        let Self { count, note, .. } = self;
        let t = theme::tokens(ui.ctx());
        let format = |colour| egui::TextFormat::simple(theme::regular(theme::BODY), colour);
        let mut job = egui::text::LayoutJob::default();
        job.append(count, theme::NO_GAP, format(t.muted));
        let after_count = if count.is_empty() {
            theme::NO_GAP
        } else {
            theme::PAD
        };
        if !note.lead.is_empty() {
            let lead = if note.warm { t.amber } else { t.faint };
            job.append(&format!("{} ", note.lead), after_count, format(lead));
        }
        if !note.rest.is_empty() {
            let gap = if note.lead.is_empty() {
                after_count
            } else {
                theme::NO_GAP
            };
            job.append(note.rest, gap, format(t.faint));
        }
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.painter().layout_job(job)
    }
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

pub(crate) fn cut_words(parts: [(&egui::Galley, &str); 2]) -> String {
    let cut = parts.into_iter().filter(|(galley, _)| galley.elided);
    cut.map(|(_, words)| words).collect::<Vec<_>>().join("\n")
}

pub fn truncated(
    ui: &Ui,
    text: impl Into<String>,
    font: egui::FontId,
    colour: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::single_section(text.into(), egui::TextFormat::simple(font, colour));
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

pub fn selectable(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(true).truncate()
}

pub fn selectable_wrap(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(true).wrap()
}

pub fn pending(ui: &mut Ui, waits: bool, draw: impl FnOnce(&mut Ui) -> Response) -> Response {
    let response = busy_faded(ui, waits, draw);
    if waits {
        ui.ctx()
            .accesskit_node_builder(response.id, egui::accesskit::Node::set_busy);
    }
    response
}

pub fn busy_faded<R>(ui: &mut Ui, busy: bool, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let key = Id::unique(BUSY_FADE);
    let opacity = ui.opacity();
    let outer = ui.ctx().data(|data| data.get_temp::<Id>(key));
    if busy {
        let here = ui.unique_id();
        ui.ctx().data_mut(|data| data.insert_temp(key, here));
        ui.set_opacity(theme::BUSY_OPACITY);
    }
    let drawn = draw(ui);
    if busy {
        ui.ctx().data_mut(|data| match outer {
            Some(outer) => {
                data.insert_temp(key, outer);
            }
            None => data.remove::<Id>(key),
        });
    }
    ui.set_opacity(opacity);
    drawn
}

pub fn refused(ui: &mut Ui, reason: &str) {
    let t = theme::tokens(ui.ctx());
    ui.label(egui::RichText::new(reason).color(t.red));
}

pub fn status_width(ui: &Ui, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let width = parts::text_width(ui.ctx(), text, theme::regular(theme::BODY));
    theme::STATUS_DOT_BOX + theme::STATUS_DOT_GAP + width
}

pub fn status_in(ui: &mut Ui, rect: Rect, text: &str, dot_colour: Color32, muted: bool) {
    if text.is_empty() {
        return;
    }
    let t = theme::tokens(ui.ctx());
    let ink = if muted { t.muted } else { t.text };
    let radius = (theme::STATUS_DOT_BOX / 2.0 - 0.5).max(1.0);
    ui.painter().circle_filled(
        Pos2::new(rect.left() + theme::STATUS_DOT_BOX / 2.0, rect.center().y),
        radius,
        t.mark(dot_colour),
    );
    let room = (rect.width() - theme::STATUS_DOT_BOX - theme::STATUS_DOT_GAP).max(0.0);
    let galley = truncated(ui, text, theme::regular(theme::BODY), ink, room);
    let x = rect.left() + theme::STATUS_DOT_BOX + theme::STATUS_DOT_GAP;
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
}

pub fn status(ui: &mut Ui, text: &str, dot_colour: Color32, muted: bool) -> Response {
    let width = status_width(ui, text);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, theme::ROW), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    status_in(ui, rect, text, dot_colour, muted);
    response
}

#[derive(Clone, Default)]
struct RecordedHeaders {
    frame: u64,
    current: Vec<Rect>,
    prev: Vec<Rect>,
}

fn recorded_headers_id() -> egui::Id {
    egui::Id::unique("prw recorded headers")
}

fn dismissed_tooltip_id() -> egui::Id {
    egui::Id::unique("prw dismissed tooltip")
}

pub fn record_header(ctx: &egui::Context, rect: Rect) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<RecordedHeaders>(recorded_headers_id());
        if state.frame != now {
            state.prev = std::mem::take(&mut state.current);
            state.frame = now;
        }
        state.current.push(rect);
    });
}

fn recorded_headers(ctx: &egui::Context) -> Vec<Rect> {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<RecordedHeaders>(recorded_headers_id()))
        .map_or_else(Vec::new, |state| {
            if state.frame == now {
                let mut all = state.current;
                all.extend(state.prev);
                all
            } else if state.frame + 1 == now {
                state.current
            } else {
                Vec::new()
            }
        })
}

struct TooltipPlace {
    outside: bool,
    overlaps_header: bool,
    overlap: f32,
    align: egui::RectAlign,
}

impl TooltipPlace {
    fn cmp_rank(&self, other: &Self) -> std::cmp::Ordering {
        self.outside
            .cmp(&other.outside)
            .then_with(|| self.overlaps_header.cmp(&other.overlaps_header))
            .then_with(|| self.overlap.total_cmp(&other.overlap))
    }
}

fn tooltip_aligns(ctx: &egui::Context, anchor: Rect, text: &str) -> [egui::RectAlign; 8] {
    let style = ctx.global_style();
    let galley = ctx.fonts_mut(|fonts| {
        fonts.layout(
            text.to_owned(),
            theme::regular(theme::BODY),
            Color32::TRANSPARENT,
            style.spacing.tooltip_width,
        )
    });
    let size =
        galley.size() + style.spacing.menu_margin.sum() + egui::Vec2::splat(theme::TIGHT_GAP);
    let headers = recorded_headers(ctx);
    let viewport = ctx.viewport_rect();
    let candidates = [
        egui::RectAlign::BOTTOM_START,
        egui::RectAlign::BOTTOM_END,
        egui::RectAlign::TOP_START,
        egui::RectAlign::TOP_END,
        egui::RectAlign::LEFT,
        egui::RectAlign::RIGHT,
        egui::RectAlign::LEFT_START,
        egui::RectAlign::RIGHT_START,
    ];
    let mut ranked = candidates.map(|align| {
        let rect = align.align_rect(&anchor, size, theme::TIGHT_GAP);
        let inside = viewport.contains_rect(rect);
        let overlap: f32 = headers
            .iter()
            .filter_map(|header| {
                let cut = rect.intersect(*header);
                cut.is_positive().then(|| cut.width() * cut.height())
            })
            .sum();
        TooltipPlace {
            outside: !inside,
            overlaps_header: overlap > 0.0,
            overlap,
            align,
        }
    });
    ranked.sort_by(TooltipPlace::cmp_rank);
    ranked.map(|place| place.align)
}

#[derive(Clone, Copy)]
enum TooltipWhen {
    Enabled,
    Disabled,
}

impl TooltipWhen {
    fn matches(self, response: &Response) -> bool {
        match self {
            Self::Enabled => response.enabled(),
            Self::Disabled => !response.enabled(),
        }
    }

    fn pointer_over(self, response: &Response) -> bool {
        match self {
            Self::Enabled => response.hovered() || response.container_contains_pointer(),
            Self::Disabled => response
                .ctx
                .rect_contains_pointer(response.layer_id, response.rect),
        }
    }

    fn open(self, response: &Response) -> egui::Tooltip<'_> {
        match self {
            Self::Enabled => egui::Tooltip::for_enabled(response),
            Self::Disabled => egui::Tooltip::for_disabled(response),
        }
    }

    fn describe(ctx: &egui::Context, id: egui::Id, text: &str) {
        if ctx.has_accesskit_node(id) {
            ctx.accesskit_node_builder(id, |node| {
                if node.description().is_none() {
                    node.set_description(text);
                }
                if node.role() != egui::accesskit::Role::Label
                    && node.role() != egui::accesskit::Role::GenericContainer
                    && node.labelled_by().is_empty()
                    && node.label().is_none_or(str::is_empty)
                {
                    node.set_label(text);
                }
            });
        }
    }

    fn show(self, response: Response, text: &str) -> Response {
        if text.is_empty() || !self.matches(&response) {
            return response;
        }
        let ctx = response.ctx.clone();
        Self::describe(&ctx, response.id, text);
        let dismissed = ctx
            .data(|d| d.get_temp::<Option<egui::Id>>(dismissed_tooltip_id()))
            .flatten();
        if dismissed == Some(response.id) {
            if self.pointer_over(&response) {
                return response;
            }
            ctx.data_mut(|d| d.remove::<Option<egui::Id>>(dismissed_tooltip_id()));
        }
        let mut tip = self.open(&response).gap(theme::TIGHT_GAP);
        if !tip.popup.is_open() {
            return response;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.data_mut(|d| d.insert_temp(dismissed_tooltip_id(), Some(response.id)));
            return response;
        }
        let ordered = tooltip_aligns(&ctx, response.rect, text);
        let [first, ref rest @ ..] = ordered;
        tip.popup = tip.popup.align(first).align_alternatives(rest);
        tip.show(|ui| {
            let t = theme::tokens(ui.ctx());
            ui.label(egui::RichText::new(text).color(t.text));
        });
        response
    }
}

pub fn tooltip(response: Response, text: &str) -> Response {
    TooltipWhen::Enabled.show(response, text)
}

pub fn disabled_tooltip(response: Response, text: &str) -> Response {
    TooltipWhen::Disabled.show(response, text)
}
