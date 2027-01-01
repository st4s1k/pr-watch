mod buttons;
mod headers;
mod tooltip;

use crate::icons::Icon;
use crate::parts;
pub use crate::summaryfold::summary_fold;
use crate::theme::{self, Palette, Tone};
use egui::{
    self, Align2, Color32, Id, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui, WidgetInfo,
};
use std::f32::consts::FRAC_PI_2;

pub use buttons::{
    back_link, chip, chrome_button_high, chrome_icon_button, icon_button, icon_button_ready,
    icon_button_sized, icon_button_tip, link, link_words, main_button, main_button_high,
    muted_link, stop_link, switch, switch_on_chrome, ChromeLook, IconSlot, SWITCH_WIDTH,
};
pub use headers::{
    fold_header, group_fold, head_ground, setting_fold, setting_fold_with, story_band,
    story_header, FoldNote, HeadRects,
};
pub use tooltip::{disabled_tooltip, record_header, tooltip};

const ARC: u8 = 5;
const BUSY_FADE: &str = "prw-busy-fade";
const FOCUS_MODE: &str = "prw-focus-mode";

#[derive(Clone, Copy)]
struct FocusMode {
    pass: u64,
    keyboard: bool,
}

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
        ui.painter()
            .rect_filled(top, theme::NO_GAP, theme::brand_fill(ui.ctx()));
    }
    response
}

pub fn radio_ink(ui: &mut Ui, on: bool) {
    let t = theme::tokens(ui.ctx());
    if on && t.shapes.radio_ink == theme::RadioInk::Brand {
        let ink = if theme::window_focused(ui.ctx()) {
            t.brand_edge
        } else {
            t.inactive_brand()
        };
        let w = &mut ui.visuals_mut().widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.fg_stroke.color = ink;
        }
    }
}

fn picked_shape_for(
    t: &Palette,
    active: bool,
    rect: Rect,
    corner: impl Into<egui::CornerRadius>,
) -> Shape {
    let fill = if active {
        t.selected
    } else {
        t.inactive_selected()
    };
    if t.shapes.picked_row == theme::PickedRow::Bar {
        let bar = Rect::from_min_size(rect.min, egui::vec2(theme::PICKED_BAR, rect.height()));
        let accent = if active { t.brand } else { t.inactive_brand() };
        return Shape::Vec(vec![
            Shape::rect_filled(rect, theme::NO_GAP, fill),
            Shape::rect_filled(bar, theme::NO_GAP, accent),
        ]);
    }
    Shape::rect_filled(rect, corner, fill)
}

pub fn picked_shape(t: &Palette, rect: Rect, corner: impl Into<egui::CornerRadius>) -> Shape {
    picked_shape_for(t, true, rect, corner)
}

pub fn picked_shape_in(ui: &Ui, rect: Rect, corner: impl Into<egui::CornerRadius>) -> Shape {
    picked_shape_for(
        theme::tokens(ui.ctx()),
        theme::window_focused(ui.ctx()),
        rect,
        corner,
    )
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

fn editing_text(ctx: &egui::Context) -> bool {
    ctx.memory(egui::Memory::focused)
        .is_some_and(|id| egui::text_edit::TextEditState::load(ctx, id).is_some())
}

pub fn focus_visible(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    let key = Id::unique(FOCUS_MODE);
    let cached = ctx.data(|d| d.get_temp::<FocusMode>(key));
    let keyboard = if let Some(state) = cached.filter(|s| s.pass == pass) {
        state.keyboard
    } else {
        let mut mode = cached.is_some_and(|s| s.keyboard);
        let editing = editing_text(ctx);
        ctx.input(|i| {
            let mut saw_pointer_event = false;
            for event in &i.events {
                match event {
                    egui::Event::PointerButton { pressed: true, .. } => {
                        mode = false;
                        saw_pointer_event = true;
                    }
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        let plain = !modifiers.command
                            && !modifiers.ctrl
                            && !modifiers.alt
                            && !modifiers.mac_cmd;
                        if plain {
                            match key {
                                egui::Key::Tab => mode = true,
                                egui::Key::ArrowUp
                                | egui::Key::ArrowDown
                                | egui::Key::ArrowLeft
                                | egui::Key::ArrowRight
                                    if !editing =>
                                {
                                    mode = true;
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            if !saw_pointer_event && i.pointer.any_pressed() {
                mode = false;
            }
        });
        ctx.data_mut(|d| {
            d.insert_temp(
                key,
                FocusMode {
                    pass,
                    keyboard: mode,
                },
            )
        });
        mode
    };
    keyboard && theme::window_focused(ctx)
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
    let visible = focus_visible(ui.ctx());
    if ui.is_enabled() && res.has_focus() && visible {
        focus_ring(ui, rect, radius);
    }
}

pub fn info_icon(ui: &mut Ui, name: &str, more: &str) {
    if more.is_empty() {
        return;
    }
    let t = theme::tokens(ui.ctx());
    let (rect, res) = ui.allocate_exact_size(egui::Vec2::splat(theme::ICON), Sense::click());
    let visible = focus_visible(ui.ctx());
    let focused = res.has_focus() && visible;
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
