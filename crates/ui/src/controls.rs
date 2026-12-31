use crate::icons::Icon;
use crate::menurow::MenuRow;
use crate::theme::{self, regular, Palette, BODY, CONTROL_HIGH, ICON_BOX, SMALL};
use crate::widgets::{disabled_look, solid_when_disabled};
use egui::{
    self, accesskit::Role, pos2, vec2, AtomExt, Color32, Context, CursorIcon, Id, IdSalt, Image,
    Pos2, Rect, Response, RichText, Sense, Stroke, Ui, WidgetInfo,
};
use num_traits::ToPrimitive;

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

#[derive(Default)]
pub struct Barred<'a> {
    pub options: &'a [String],
    pub note: &'a str,
}

pub fn button<'a>(atoms: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    egui::Button::new(atoms).wrap_mode(egui::TextWrapMode::Extend)
}

pub fn field(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).align(egui::Align2::LEFT_CENTER)
}

pub fn image_button<'a>(
    icon: impl Into<Image<'a>>,
    words: impl Into<egui::WidgetText>,
) -> egui::Button<'a> {
    egui::Button::image_and_text(icon, words).wrap_mode(egui::TextWrapMode::Extend)
}

pub fn button_face<'a>(icon: Image<'a>, words: &str, kind: Kind, t: &Palette) -> egui::Button<'a> {
    inked_button(icon, words, kind.colour(t))
}

fn inked_button<'a>(icon: Image<'a>, words: &str, ink: Color32) -> egui::Button<'a> {
    image_button(icon.tint(ink), RichText::new(words).color(ink))
}

fn framed_button(
    ui: &mut Ui,
    ink: Color32,
    draw: impl FnOnce(&mut Ui, Color32) -> Response,
) -> Response {
    let off = (!ui.is_enabled()).then(|| disabled_look(theme::tokens(ui.ctx())));
    let before = ui.visuals().widgets.clone();
    if let Some(off) = &off {
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.inactive, &mut widgets.noninteractive] {
            state.weak_bg_fill = off.fill;
            state.bg_stroke = Stroke::new(theme::KIT_STROKE, off.edge);
        }
    }
    let ink = off.map_or(ink, |off| off.ink);
    let response = solid_when_disabled(ui, |ui| draw(ui, ink));
    ui.visuals_mut().widgets = before;
    response
}

pub fn plain_button(ui: &mut Ui, icon: Image<'_>, words: &str, kind: Kind) -> Response {
    framed_button(ui, kind.colour(theme::tokens(ui.ctx())), |ui, ink| {
        ui.add(inked_button(icon, words, ink))
    })
}

pub fn green_face<'a>(atoms: impl egui::IntoAtoms<'a>, t: &Palette) -> egui::Button<'a> {
    button(atoms)
        .fill(t.green_wash)
        .stroke(Stroke::new(theme::KIT_STROKE, t.brand_edge))
}

pub fn hand_button<'a>(ui: &mut Ui, words: impl egui::IntoAtoms<'a>) -> Response {
    ui.add(button(words))
        .on_hover_cursor(CursorIcon::PointingHand)
}

pub fn danger_button(ui: &mut Ui, icon: Option<Image<'_>>, words: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let before = ui.visuals().widgets.clone();
    let rest = if theme::forced_hover(ui.ctx()) {
        t.red
    } else {
        t.power_edge
    };
    let widgets = &mut ui.visuals_mut().widgets;
    for (state, edge) in [
        (&mut widgets.inactive, rest),
        (&mut widgets.noninteractive, t.power_edge),
        (&mut widgets.hovered, t.red),
        (&mut widgets.active, t.red),
    ] {
        state.weak_bg_fill = t.power_fill;
        state.bg_stroke = Stroke::new(theme::KIT_STROKE, edge);
    }
    let response = framed_button(ui, t.red, |ui, ink| match icon {
        Some(icon) => ui.add(inked_button(icon, words, ink)),
        None => ui.add(button(RichText::new(words).color(ink))),
    });
    ui.visuals_mut().widgets = before;
    response
}

pub fn box_button(ui: &mut Ui, words: &str) -> Response {
    let ink = theme::tokens(ui.ctx()).text;
    let before = ui.visuals().widgets.clone();
    crate::question::framed(ui);
    let response = framed_button(ui, ink, |ui, ink| {
        ui.add(button(RichText::new(words).color(ink)))
    });
    ui.visuals_mut().widgets = before;
    response
}

pub fn close_mark(ui: &mut Ui, name: &str) -> Response {
    close_mark_in(ui, name, ui.visuals().weak_text_color())
}

pub fn close_mark_in(ui: &mut Ui, name: &str, ink: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(theme::ICON_BUTTON, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if response.hovered() || theme::forced_hover(ui.ctx()) {
        let wash = ui.visuals().widgets.hovered.bg_fill;
        ui.painter().rect_filled(rect, theme::corner(), wash);
    }
    let mark = Rect::from_center_size(rect.center(), egui::Vec2::splat(theme::CLOSE_MARK));
    Icon::Close.paint(ui, mark, ink);
    crate::widgets::focus_if(ui, &response, rect, theme::corner());
    crate::widgets::tooltip(response, name)
}

pub fn toggle_face<'a>(
    atoms: impl egui::IntoAtoms<'a>,
    open: bool,
    t: &Palette,
) -> egui::Button<'a> {
    let edge = if open { t.edge } else { Color32::TRANSPARENT };
    let face = button(atoms)
        .frame_when_inactive(open)
        .stroke(Stroke::new(theme::KIT_STROKE, edge));
    if open {
        face.fill(t.chrome_active)
    } else {
        face
    }
}

pub fn toggle_face_around(ui: &Ui) -> f32 {
    2.0 * (ui.spacing().button_padding.x + theme::KIT_STROKE)
}

pub fn pill_face<'a>(atoms: impl egui::IntoAtoms<'a>, open: bool, t: &Palette) -> egui::Button<'a> {
    button(atoms)
        .fill(if open { t.active_fill } else { t.panel })
        .stroke(Stroke::new(theme::KIT_STROKE, t.raised_edge))
        .image_tint_follows_text_color(true)
}

pub fn chevron_face<'a>(words: &str, t: &Palette) -> egui::Button<'a> {
    let (name, effort) = words
        .rsplit_once(" \u{b7} ")
        .map_or((words, String::new()), |(name, effort)| {
            (name, format!("\u{b7} {effort}"))
        });
    let name = RichText::new(name).color(t.muted).atom_shrink(true);
    let effort = RichText::new(effort).color(t.muted);
    button((name, effort, Icon::Down.image(theme::ICON).tint(t.muted)))
        .truncate()
        .min_size(vec2(theme::NO_GAP, theme::COMPOSER_BUTTON.y))
}

pub fn flat_chevron_face<'a>(words: &str, t: &Palette) -> egui::Button<'a> {
    let name = RichText::new(words).color(t.muted);
    button((name, Icon::Down.image(theme::ICON).tint(t.muted)))
        .frame_when_inactive(false)
        .min_size(vec2(theme::NO_GAP, theme::ICON_BUTTON.y))
}

pub fn key_face<'a>(words: String, colour: Color32, recording: bool) -> egui::Button<'a> {
    button(RichText::new(words).color(colour))
        .min_size(vec2(theme::KEY_FACE_WIDTH, theme::ROW))
        .selected(recording)
}

const QUIET_PAD: f32 = (CONTROL_HIGH - ICON_BOX) / 2.0;

pub fn row_button(
    ui: &mut Ui,
    icon: Image<'_>,
    words: &str,
    enabled: bool,
    tip: &str,
    why: Option<&str>,
) -> Response {
    let t = theme::tokens(ui.ctx());
    let face =
        inked_button(icon, words, t.muted).frame_when_inactive(theme::forced_hover(ui.ctx()));
    let mut res = ui.add_enabled(enabled, face);
    if !tip.is_empty() {
        res = crate::widgets::tooltip(res, tip);
    }
    if let Some(why) = why.filter(|w| !w.is_empty()) {
        res = crate::widgets::disabled_tooltip(res, why);
    }
    res
}

pub fn quiet_button(
    ui: &mut Ui,
    icon: Image<'_>,
    name: &str,
    tip: &str,
    enabled: bool,
    why: Option<&str>,
) -> Response {
    let t = theme::tokens(ui.ctx());
    let face = egui::Button::image(icon.tint(t.muted))
        .image_tint_follows_text_color(true)
        .frame_when_inactive(theme::forced_hover(ui.ctx()))
        .min_size(vec2(CONTROL_HIGH, CONTROL_HIGH));
    let pad = vec2(QUIET_PAD, QUIET_PAD);
    let mut res = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = pad;
            ui.add_enabled(enabled, face)
        })
        .inner;
    if !tip.is_empty() {
        res = crate::widgets::tooltip(res, tip);
    }
    if let Some(why) = why.filter(|w| !w.is_empty()) {
        res = crate::widgets::disabled_tooltip(res, why);
    }
    res.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, name));
    res
}

pub fn menu_item(ui: &mut Ui, words: &str) -> Response {
    menu_item_checked(ui, words, false)
}

pub fn menu_item_checked(ui: &mut Ui, words: &str, checked: bool) -> Response {
    MenuRow { picked: checked }.show(ui, words)
}

pub fn word_button(ui: &mut Ui, words: &str, colour: Color32) -> Response {
    ui.add(
        button(RichText::new(words).color(colour))
            .frame_when_inactive(theme::forced_hover(ui.ctx())),
    )
}

pub fn walk(ui: &mut Ui, icon: Image<'_>, words: &str, before: bool) -> bool {
    let t = theme::tokens(ui.ctx());
    let text = RichText::new(words).color(t.muted);
    let icon = icon.tint(t.muted);
    let face = if before {
        button((icon, text))
    } else {
        button((text, icon))
    };
    ui.add(face.frame_when_inactive(theme::forced_hover(ui.ctx())))
        .clicked()
}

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
        let hovered = res.hovered() || theme::forced_hover(ui.ctx());
        let on_fill = if theme::window_focused(ui.ctx()) {
            t.blue
        } else {
            t.inactive_brand()
        };
        let edge = if hovered {
            t.text
        } else if *on {
            on_fill
        } else {
            t.raised_edge
        };
        let mut track = t.raised.lerp_to_gamma(on_fill, how_on);
        let mut ring = edge;
        let mut knob = t.muted.lerp_to_gamma(theme::ink_on(on_fill), how_on);
        if !ui.is_enabled() {
            let disabled = disabled_look(t);
            (track, ring, knob) = (disabled.fill, disabled.edge, disabled.ink);
        }
        let radius = 0.5 * rect.height();
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        solid_when_disabled(ui, |ui| {
            let p = ui.painter();
            p.rect(rect, radius, track, (1.0, ring), egui::StrokeKind::Inside);
            p.circle_filled(pos2(x, rect.center().y), radius - 2.0, knob);
        });
        crate::widgets::focus_if(ui, &res, rect, radius);
    }
    crate::widgets::tooltip(res, hover)
}

fn worded_checkbox(ui: &mut Ui, on: &mut bool, words: &str, ink: Color32) -> Response {
    let left = ui.spacing().icon_width + ui.spacing().icon_spacing;
    let room = (ui.available_width() - left).max(theme::NO_GAP);
    let galley = ui
        .painter()
        .layout(words.to_owned(), theme::regular(theme::BODY), ink, room);
    if galley.rows.len() < 2 {
        return ui.checkbox(on, galley);
    }
    let first = galley.rows[0].height();
    let size = egui::vec2(left + galley.size().x, galley.size().y);
    let (rect, words_hit) = ui.allocate_exact_size(size, Sense::click());
    if words_hit.clicked() {
        *on = !*on;
    }
    let spot = egui::Rect::from_min_size(rect.min, egui::vec2(ui.spacing().icon_width, first));
    let mut mark = ui.new_child(egui::UiBuilder::new().max_rect(spot));
    mark.spacing_mut().interact_size.y = first;
    let mut res = mark.add(egui::Checkbox::without_text(on)) | words_hit.clone();
    if words_hit.clicked() {
        res.mark_changed();
    }
    ui.painter()
        .galley(rect.min + egui::vec2(left, theme::NO_GAP), galley, ink);
    let (enabled, on) = (ui.is_enabled(), *on);
    res.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, enabled, on, words)
    });
    res
}

pub fn checkbox(ui: &mut Ui, on: &mut bool, words: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let res = solid_when_disabled(ui, |ui| {
        ui.scope(|ui| {
            let disabled = disabled_look(t);
            let fill = if !enabled {
                disabled.fill
            } else if theme::forced_hover(ui.ctx()) {
                t.hover
            } else {
                t.bg
            };
            let hover_fill = if enabled { t.hover } else { disabled.fill };
            let edge = if enabled {
                t.raised_edge
            } else {
                disabled.edge
            };
            let tick = if enabled { t.green } else { disabled.ink };
            let w = &mut ui.style_mut().visuals.widgets;
            for (state, bg) in [
                (&mut w.inactive, fill),
                (&mut w.hovered, hover_fill),
                (&mut w.active, hover_fill),
                (&mut w.noninteractive, disabled.fill),
            ] {
                state.bg_fill = bg;
                state.bg_stroke = Stroke::new(1.0, edge);
                state.fg_stroke = Stroke::new(1.5, tick);
            }
            if words.is_empty() {
                ui.add(egui::Checkbox::without_text(on))
            } else {
                let ink = if enabled { t.text } else { disabled.ink };
                worded_checkbox(ui, on, words, ink)
            }
        })
        .inner
    });
    crate::widgets::focus_if(ui, &res, res.rect, theme::corner());
    if enabled {
        res.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        res
    }
}

pub fn info_icon(ui: &mut Ui, name: &str, more: &str) {
    crate::widgets::info_icon(ui, name, more);
}

pub fn checkbox_label(ui: &mut Ui, name: &str, enabled: bool) -> Response {
    let t = theme::tokens(ui.ctx());
    let bg = ui.painter().add(egui::Shape::Noop);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let res = ui.add(
        egui::Label::new(
            RichText::new(name)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        )
        .sense(sense),
    );
    if enabled && (res.hovered() || theme::forced_hover(ui.ctx())) {
        ui.painter().set(
            bg,
            egui::Shape::rect_filled(
                res.rect.expand2(theme::LABEL_HOVER_PAD),
                theme::corner(),
                t.hover,
            ),
        );
    }
    crate::widgets::focus_if(ui, &res, res.rect, theme::corner());
    if enabled {
        res.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        res
    }
}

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

struct Dropdown<'a, S> {
    salt: IdSalt,
    name: &'a str,
    shown: &'a str,
    face: Option<&'a str>,
    options: &'a [S],
    notes: &'a [String],
    hover: Option<&'a str>,
    barred: &'a Barred<'a>,
    inks: &'a [Color32],
}

pub fn pick_response<S: AsRef<str>>(
    ui: &mut Ui,
    salt: IdSalt,
    name: &str,
    shown: &str,
    options: &[S],
) -> (Option<String>, Response) {
    dropdown_core(
        ui,
        &Dropdown {
            salt,
            name,
            shown,
            face: None,
            options,
            notes: &[],
            hover: None,
            barred: &Barred::default(),
            inks: &[],
        },
    )
}

pub fn pick_face<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    face: &str,
    options: &[S],
) -> Option<String> {
    dropdown_core(
        ui,
        &Dropdown {
            salt: IdSalt::new(name),
            name,
            shown,
            face: Some(face),
            options,
            notes: &[],
            hover: None,
            barred: &Barred::default(),
            inks: &[],
        },
    )
    .0
}

pub fn dropdown_face<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    face: &str,
    options: &[S],
    notes: &[String],
) -> Option<String> {
    dropdown_core(
        ui,
        &Dropdown {
            salt: IdSalt::new(name),
            name,
            shown,
            face: Some(face),
            options,
            notes,
            hover: None,
            barred: &Barred::default(),
            inks: &[],
        },
    )
    .0
}

pub fn pick_inked<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    options: &[S],
    inks: &[Color32],
) -> Option<String> {
    dropdown_core(
        ui,
        &Dropdown {
            salt: IdSalt::new(name),
            name,
            shown,
            face: None,
            options,
            notes: &[],
            hover: None,
            barred: &Barred::default(),
            inks,
        },
    )
    .0
}

#[allow(clippy::too_many_arguments)]
pub fn dropdown_with<S: AsRef<str>>(
    ui: &mut Ui,
    name: &str,
    shown: &str,
    options: &[S],
    notes: &[String],
    hover: Option<&str>,
    barred: &Barred<'_>,
) -> Option<String> {
    dropdown_core(
        ui,
        &Dropdown {
            salt: IdSalt::new(name),
            name,
            shown,
            face: None,
            options,
            notes,
            hover,
            barred,
            inks: &[],
        },
    )
    .0
}

const CHEVRON: f32 = 12.0;

fn chevron(ui: &Ui, rect: Rect, open: bool) {
    let icon = if open { Icon::Up } else { Icon::Down };
    icon.paint(
        ui,
        Rect::from_center_size(rect.center(), vec2(CHEVRON, CHEVRON)),
        face_ink(ui),
    );
}

fn face_ink(ui: &Ui) -> Color32 {
    let t = theme::tokens(ui.ctx());
    ui.visuals().override_text_color.unwrap_or(t.text)
}

fn dropdown_core<S: AsRef<str>>(ui: &mut Ui, drop: &Dropdown<'_, S>) -> (Option<String>, Response) {
    let Dropdown {
        salt,
        name,
        shown,
        face,
        options,
        notes,
        hover,
        barred,
        inks,
    } = *drop;
    let face_text = face.unwrap_or(shown);
    let shown_ink = options
        .iter()
        .position(|o| o.as_ref() == shown)
        .and_then(|at| inks.get(at).copied());
    let mut picked = None;
    let min = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(min_id()))
        .unwrap_or(0.0);
    let words = egui::util::hash(face_text);
    let known = ui
        .ctx()
        .data(|d| d.get_temp::<(u64, f32)>(face_id(salt)))
        .is_some_and(|(kept, _)| kept == words);
    let width = if known { min } else { 0.0 };
    let hovered = theme::forced_hover(ui.ctx());
    let before = ui.visuals().widgets.clone();
    flat(ui.style_mut(), hovered);
    let enabled = ui.is_enabled();
    let res = egui::ComboBox::from_id_salt(salt)
        .selected_text(RichText::new(face_text).color(shown_ink.unwrap_or_else(|| face_ink(ui))))
        .icon(|ui, rect, _, open| chevron(ui, rect, open))
        .width(width)
        .wrap_mode(egui::TextWrapMode::Extend)
        .show_ui(ui, |ui| {
            if !enabled {
                ui.disable();
            }
            ui.set_min_width(theme::MENU_MIN);
            ui.spacing_mut().button_padding = MenuRow::PADDING;
            for (i, o) in options.iter().enumerate() {
                let selected = o.as_ref() == shown;
                let ink = inks.get(i).copied();
                if row(ui, o.as_ref(), selected, notes.get(i), barred, ink) {
                    picked = Some(o.as_ref().to_string());
                }
            }
        });
    ui.visuals_mut().widgets = before;
    if !known {
        let natural = res.response.rect.width();
        ui.ctx()
            .data_mut(|d| d.insert_temp(face_id(salt), (words, natural)));
        ui.ctx().request_repaint();
    }
    res.response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), name);
        info.current_text_value = Some(shown.to_string());
        info
    });
    let response = if let Some(words) = hover {
        ui.ctx()
            .accesskit_node_builder(res.response.id, |node| node.set_description(words));
        crate::widgets::tooltip(res.response, words)
    } else {
        res.response
    };
    (picked, response)
}

fn row(
    ui: &mut Ui,
    name: &str,
    selected: bool,
    note: Option<&String>,
    barred: &Barred<'_>,
    ink: Option<Color32>,
) -> bool {
    let t = theme::tokens(ui.ctx());
    let menu_row = MenuRow { picked: selected };
    if barred.options.iter().any(|o| o == name) {
        let words = (
            RichText::new(name).color(t.faint),
            RichText::new(format!(" {}", barred.note))
                .font(regular(SMALL))
                .color(t.faint),
        );
        ui.add_enabled_ui(false, |ui| menu_row.show(ui, words));
        return false;
    }
    let Some(note) = note.filter(|n| !n.is_empty()) else {
        let words = ink.map_or_else(|| RichText::new(name), |ink| RichText::new(name).color(ink));
        return menu_row.show(ui, words).clicked();
    };
    let words = (
        RichText::new(name).color(t.text),
        RichText::new(note).font(regular(SMALL)).color(t.faint),
    );
    let res = menu_row.show(ui, words);
    res.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name));
    ui.ctx()
        .accesskit_node_builder(res.id, |node| node.set_description(note.as_str()));
    res.clicked()
}

fn face_id(salt: IdSalt) -> Id {
    Id::unique(("board-window-face", salt))
}

pub fn face_width(ctx: &Context, salt: IdSalt) -> Option<f32> {
    ctx.data(|d| d.get_temp::<(u64, f32)>(face_id(salt)))
        .map(|(_, w)| w)
}

pub fn widest_face(ctx: &Context, salts: impl IntoIterator<Item = IdSalt>) -> Option<f32> {
    salts
        .into_iter()
        .try_fold(0.0f32, |most, salt| Some(most.max(face_width(ctx, salt)?)))
}

fn min_id() -> Id {
    Id::unique("board-window-face-min")
}

pub fn sized<R>(ui: &mut Ui, wide: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.ctx().data_mut(|d| d.insert_temp(min_id(), wide));
    let r = add(ui);
    ui.ctx().data_mut(|d| d.insert_temp(min_id(), 0.0f32));
    r
}

pub fn web_link(ui: &mut Ui, words: &str, url: &str) {
    let t = theme::tokens(ui.ctx());
    let colour = if ui.is_enabled() {
        theme::Tone::Blue.colour(t)
    } else {
        disabled_look(t).ink
    };
    let mut text = RichText::new(words).font(regular(BODY)).color(colour);
    if theme::forced_hover(ui.ctx()) {
        text = text.underline();
    }
    if solid_when_disabled(ui, |ui| ui.link(text)).clicked() {
        crate::weburl::WebUrl::open(ui.ctx(), url);
    }
}

pub fn dot(ui: &mut Ui, colour: Color32, filled: bool) {
    raw_dot(ui, theme::tokens(ui.ctx()).mark(colour), filled);
}

pub fn line_dot(ui: &mut Ui, colour: Color32, filled: bool) {
    let line = egui::vec2(
        theme::DOT_BOX.x,
        ui.text_style_height(&egui::TextStyle::Body),
    );
    let middle = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(line, middle, |ui| dot(ui, colour, filled));
}

pub fn raw_dot(ui: &mut Ui, colour: Color32, filled: bool) {
    let (r, _) = ui.allocate_exact_size(theme::DOT_BOX, Sense::hover());
    if filled {
        ui.painter().circle_filled(r.center(), 3.0, colour);
    } else {
        ui.painter().circle_stroke(r.center(), 2.5, (1.2, colour));
    }
}

pub fn breath_alpha(time: f64, reduced: bool) -> f32 {
    if reduced {
        return 1.0;
    }
    let wave = (time * std::f64::consts::PI).cos() * 0.5 + 0.5;
    (0.45 + 0.55 * wave).to_f32().unwrap_or(1.0)
}

pub fn paint_breathing_dot(ui: &Ui, center: Pos2, colour: Color32) {
    let colour = theme::tokens(ui.ctx()).mark(colour);
    let reduced = theme::reduced_motion(ui.ctx());
    let alpha = breath_alpha(ui.input(|i| i.time), reduced);
    ui.painter()
        .circle_filled(center, 3.0, colour.gamma_multiply(alpha));
    let box_rect = Rect::from_center_size(center, theme::DOT_BOX);
    if !reduced && ui.is_rect_visible(box_rect) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }
}

pub fn breathing_dot(ui: &mut Ui, colour: Color32) {
    let (r, _) = ui.allocate_exact_size(theme::DOT_BOX, Sense::hover());
    paint_breathing_dot(ui, r.center(), colour);
}
