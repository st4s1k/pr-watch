// The shared controls: an action button face, a step button, an on/off switch, a framed checkbox, a flat dropdown with
// its natural width measurement, a web link, and a small status dot.
use crate::theme::{self, regular, Palette, BODY, SMALL};
use egui::{
    self, accesskit::Role, pos2, vec2, Color32, Context, Id, Image, Rect, Response, RichText,
    Sense, Stroke, Ui, WidgetInfo,
};

/// How an action looks: most are plain; Stop says what it does in red
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Danger,
}

impl Kind {
    pub fn colour(self, t: &Palette) -> Color32 {
        match self {
            Kind::Plain => t.text,
            Kind::Danger => t.red,
        }
    }
}

/// The options of a dropdown that cannot be picked, and the dim note after each one's name ("never for a review")
#[derive(Default)]
pub struct Barred<'a> {
    pub options: &'a [String],
    pub note: &'a str,
}

/// An action's button as drawn, not yet added: for one that may be greyed
pub fn button_face<'a>(icon: Image<'a>, words: &str, kind: Kind, t: &Palette) -> egui::Button<'a> {
    let colour = kind.colour(t);
    egui::Button::image_and_text(icon, RichText::new(words).color(colour))
        .image_tint_follows_text_color(true)
}

/// The same button added straight to `ui`, with no hover text of its own
pub fn plain_button(ui: &mut Ui, icon: Image<'_>, words: &str, kind: Kind) -> Response {
    let t = theme::tokens(ui.ctx());
    ui.add(button_face(icon, words, kind, t))
}

/// A step button with a chevron on the side it goes, framed only under the pointer
pub fn walk(ui: &mut Ui, icon: Image<'_>, words: &str, before: bool) -> bool {
    let t = theme::tokens(ui.ctx());
    let text = RichText::new(words).color(t.muted);
    let button = if before {
        egui::Button::new((icon, text))
    } else {
        egui::Button::new((text, icon))
    };
    ui.add(
        button
            .image_tint_follows_text_color(true)
            .frame_when_inactive(theme::forced_hover(ui.ctx())),
    )
    .clicked()
}

/// An on/off switch, from egui_demo_lib's demo/toggle_switch.rs (`toggle_ui`, MIT or Apache-2.0, as egui): the
/// accent when on, the raised surface when off, its knob sliding
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str, hover: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let size = vec2(28.0, 16.0);
    let (rect, mut res) = ui.allocate_exact_size(size, Sense::click());
    if res.clicked() {
        *on = !*on;
        res.mark_changed();
    }
    res.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, name));
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(res.id, *on);
        let track = t.raised.lerp_to_gamma(t.blue, how_on);
        let edge = if res.hovered() || theme::forced_hover(ui.ctx()) {
            t.faint
        } else {
            Color32::TRANSPARENT
        };
        let radius = 0.5 * rect.height();
        let p = ui.painter();
        p.rect(rect, radius, track, (1.0, edge), egui::StrokeKind::Inside);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let knob = t.muted.lerp_to_gamma(t.knob, how_on);
        p.circle_filled(pos2(x, rect.center().y), radius - 2.0, knob);
    }
    res.on_hover_text(hover)
}

/// egui's checkbox with its box visible: a 1 px hairline edge on the surface, at rest and under the pointer
pub fn checkbox(ui: &mut Ui, on: &mut bool, words: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        for state in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            state.bg_fill = t.bg;
            state.bg_stroke = Stroke::new(1.0, t.hair);
        }
        ui.checkbox(on, words)
    })
    .inner
}

/// A dropdown's face does not look like a button: at rest no fill and no border, only its value and chevron; under the
/// pointer and while open, the faint hover fill, radius 3, still no border
fn flat(style: &mut egui::Style, hovered: bool) {
    let w = &mut style.visuals.widgets;
    let lit = w.hovered.bg_fill;
    w.inactive.weak_bg_fill = if hovered { lit } else { Color32::TRANSPARENT };
    w.inactive.bg_stroke = Stroke::NONE;
    for state in [&mut w.hovered, &mut w.active, &mut w.open] {
        state.weak_bg_fill = lit;
        state.bg_stroke = Stroke::NONE;
    }
}

/// A flat dropdown with a custom chevron painter, hover text when `hover` has one, and greyed `barred` options
#[allow(clippy::too_many_arguments)]
pub fn dropdown_with<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    options: &[S],
    notes: &[String],
    hover: Option<&str>,
    barred: &Barred<'_>,
    chevron: impl FnOnce(&Ui, Rect, bool) + 'static,
) -> Option<String> {
    let t = theme::tokens(ui.ctx());
    let mut picked = None;
    let min = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(min_id()))
        .unwrap_or(0.0);
    let words = egui::util::hash(shown);
    let known = ui
        .ctx()
        .data(|d| d.get_temp::<(u64, f32)>(face_id(name)))
        .is_some_and(|(kept, _)| kept == words);
    let width = if known { min } else { 0.0 };
    let hovered = theme::forced_hover(ui.ctx());
    let before = ui.visuals().widgets.clone();
    flat(ui.style_mut(), hovered);
    let res = egui::ComboBox::from_id_salt(name)
        .selected_text(
            RichText::new(shown).color(ui.visuals().override_text_color.unwrap_or(t.text)),
        )
        .icon(|ui, rect, _, open| chevron(ui, rect, open))
        .width(width)
        .wrap_mode(egui::TextWrapMode::Extend) // a face never parts its words
        .show_ui(ui, |ui| {
            ui.set_min_width(120.0);
            for (i, o) in options.iter().enumerate() {
                if row(ui, o.as_ref(), o.as_ref() == shown, notes.get(i), barred) {
                    picked = Some(o.as_ref().to_string());
                }
            }
        });
    ui.visuals_mut().widgets = before;
    if !known {
        let natural = res.response.rect.width();
        ui.ctx()
            .data_mut(|d| d.insert_temp(face_id(name), (words, natural)));
        ui.ctx().request_repaint();
    }
    res.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(shown.to_string());
        info
    });
    if let Some(words) = hover {
        ui.ctx()
            .accesskit_node_builder(res.response.id, |node| node.set_description(words));
        let _ = res.response.on_hover_ui(|ui| {
            ui.set_max_width(360.0);
            ui.label(words);
        });
    }
    picked
}

/// A menu row: the option's name, then its note; a barred option is greyed and gives no press
fn row(
    ui: &mut Ui,
    name: &str,
    selected: bool,
    note: Option<&String>,
    barred: &Barred<'_>,
) -> bool {
    let t = theme::tokens(ui.ctx());
    if barred.options.iter().any(|o| o == name) {
        let words = (
            RichText::new(name).color(t.faint),
            RichText::new(format!(" {}", barred.note))
                .font(regular(SMALL))
                .color(t.faint),
        );
        ui.add_enabled(false, egui::Button::selectable(selected, words));
        return false;
    }
    let Some(note) = note else {
        return ui.selectable_label(selected, name).clicked();
    };
    let words = (
        RichText::new(name).color(t.text),
        RichText::new(note).font(regular(SMALL)).color(t.faint),
    );
    let res = ui.add(egui::Button::selectable(selected, words));
    res.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name));
    ui.ctx()
        .accesskit_node_builder(res.id, |node| node.set_description(note.as_str()));
    res.clicked()
}

fn face_id(name: &str) -> Id {
    Id::unique(("board-window-face", name))
}

/// How wide the dropdown `name` is by its words and chevron alone (not as widened), None before it was drawn
pub fn face_width(ctx: &Context, name: &str) -> Option<f32> {
    ctx.data(|d| d.get_temp::<(u64, f32)>(face_id(name)))
        .map(|(_, w)| w)
}

/// The widest natural face of the dropdowns `names`, None until every one has been drawn once
pub fn widest_face(ctx: &Context, names: impl IntoIterator<Item = String>) -> Option<f32> {
    names
        .into_iter()
        .try_fold(0.0f32, |most, name| Some(most.max(face_width(ctx, &name)?)))
}

fn min_id() -> Id {
    Id::unique("board-window-face-min")
}

/// The dropdowns drawn in `add` are `wide` points wide at least (a column's one width)
pub fn sized<R>(ui: &mut Ui, wide: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.ctx().data_mut(|d| d.insert_temp(min_id(), wide));
    let r = add(ui);
    ui.ctx().data_mut(|d| d.insert_temp(min_id(), 0.0f32));
    r
}

/// A link that opens a page in the browser
pub fn web_link(ui: &mut Ui, words: &str, url: &str) {
    let mut text = RichText::new(words).font(regular(BODY));
    if theme::forced_hover(ui.ctx()) {
        text = text.underline();
    }
    if ui.link(text).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

/// A small status dot: filled for on or done, a ring for off or waiting
pub fn dot(ui: &mut Ui, colour: Color32, filled: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(8.0, 10.0), Sense::hover());
    if filled {
        ui.painter().circle_filled(r.center(), 3.0, colour);
    } else {
        ui.painter().circle_stroke(r.center(), 2.5, (1.2, colour));
    }
}
