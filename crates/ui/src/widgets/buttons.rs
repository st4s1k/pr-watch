use super::{disabled_look, focus_if, focus_ring, focus_visible, solid_when_disabled, tooltip};
use crate::icons::Icon;
use crate::theme::{self, Tone};
use egui::{self, Align2, Color32, Pos2, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo};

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
    let active = theme::window_focused(ui.ctx());
    let on_fill = if on_chrome {
        if active {
            t.on_chrome_tone(Tone::Green)
        } else {
            t.on_chrome_muted
        }
    } else if active {
        t.brand_edge
    } else {
        t.inactive_brand()
    };
    let off_fill = if on_chrome { t.chrome_active } else { t.face };
    let off_edge = if on_chrome {
        t.on_chrome_muted
    } else {
        t.raised_edge
    };
    let hover_edge = if on_chrome { t.on_chrome } else { t.text };
    let off_knob = if on_chrome { t.on_chrome } else { t.muted };
    let on_knob = if active && !on_chrome && t.shapes.switch_knob == theme::SwitchKnob::White {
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
    focus_if(ui, &response, rect, rect.height() * 0.5);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub struct IconSlot {
    pub rect: Rect,
    pub response: Response,
}

impl IconSlot {
    pub fn allocate(ui: &mut Ui, name: &str, size: egui::Vec2) -> Self {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
        Self { rect, response }
    }

    pub fn focused(&self) -> bool {
        self.response.has_focus()
    }

    pub fn hovered(&self) -> bool {
        self.response.hovered() || theme::forced_hover(&self.response.ctx)
    }

    pub fn paint(self, ui: &mut Ui, icon: Icon, tip: &str, on: bool, shown: bool) -> Response {
        let hovered = self.hovered();
        if !shown && !hovered && !self.focused() {
            return self.response;
        }
        let t = theme::tokens(ui.ctx());
        if on || hovered {
            let fill = if on {
                ui.visuals().widgets.open.bg_fill
            } else {
                ui.visuals().widgets.hovered.bg_fill
            };
            ui.painter().rect_filled(self.rect, theme::corner(), fill);
        }
        let colour = if on {
            ui.visuals().override_text_color.unwrap_or(t.text)
        } else {
            ui.visuals().weak_text_color()
        };
        icon.paint(
            ui,
            Rect::from_center_size(self.rect.center(), egui::Vec2::splat(theme::ICON)),
            colour,
        );
        focus_if(ui, &self.response, self.rect, theme::corner());
        tooltip(self.response, tip)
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
    IconSlot::allocate(ui, name, size).paint(ui, icon, tip, on, true)
}

pub struct ChromeLook {
    pub ink: Color32,
    pub fill: Color32,
    pub edge: Color32,
    pub hover_ink: Color32,
    pub hover_fill: Color32,
    pub hover_edge: Color32,
}

pub fn chrome_icon_button(ui: &mut Ui, icon: Icon, name: &str, look: &ChromeLook) -> Response {
    let (rect, response) = ui.allocate_exact_size(theme::ICON_BUTTON, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    let (ink, fill, edge) = if hovered {
        (look.hover_ink, look.hover_fill, look.hover_edge)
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
    focus_if(ui, &response, rect, theme::corner());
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
    let visible = focus_visible(ui.ctx());
    if ready && response.has_focus() && visible {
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
    focus_if(ui, &response, rect, theme::corner());
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub fn chrome_button_high(ui: &mut Ui, words: &str, height: f32) -> Response {
    solid_when_disabled(ui, |ui| paint_chrome_button(ui, words, height))
}

fn paint_chrome_button(ui: &mut Ui, words: &str, height: f32) -> Response {
    let t = theme::tokens(ui.ctx());
    let enabled = ui.is_enabled();
    let disabled = disabled_look(t);
    let ink = if enabled { t.on_chrome } else { disabled.ink };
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
        (true, true) => t.chrome_hover,
        (true, false) => Color32::TRANSPARENT,
    };
    let edge = match (enabled, hovered) {
        (false, _) => disabled.edge,
        (true, true) => t.on_chrome,
        (true, false) => t.chrome_edge,
    };
    ui.painter().rect(
        rect,
        theme::corner(),
        fill,
        Stroke::new(theme::KIT_STROKE, edge),
        egui::StrokeKind::Inside,
    );
    focus_if(ui, &response, rect, theme::corner());
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, ink);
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
    let active = theme::window_focused(ui.ctx());
    let disabled = disabled_look(t);
    let active_ink = if active {
        t.main_ink
    } else {
        t.inactive_main_ink()
    };
    let ink = if enabled { active_ink } else { disabled.ink };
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
    let fill = match (enabled, hovered, active) {
        (false, _, _) => disabled.fill,
        (true, true, true) => t.main_hover,
        (true, false, true) => t.main_fill,
        (true, true, false) => t.inactive_main_hover(),
        (true, false, false) => t.inactive_main_fill(),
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
    let visible = focus_visible(ui.ctx());
    if enabled && response.has_focus() && visible {
        ui.painter().rect_stroke(
            rect.shrink(theme::TIGHT_GAP),
            theme::corner(),
            Stroke::new(theme::KIT_STROKE, active_ink),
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
    focus_if(ui, &response, rect, theme::corner());
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
