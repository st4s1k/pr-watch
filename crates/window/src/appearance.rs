use crate::prw::Prw;
use crate::reading::Reading;
use crate::settings::{SettingsAsk, SettingsState};
use eframe::egui::{self, vec2, Context, RichText, Sense, Ui};
use num_traits::ToPrimitive;
use prw_answers::look::Look;
use prw_ui::controls::{self, Barred};
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};
use prw_ui::widgets;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub mode: Mode,
    pub dark: String,
    pub light: String,
    pub motion: Option<bool>,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            mode: Mode::System,
            dark: Scheme::default_for(true).id.into(),
            light: Scheme::default_for(false).id.into(),
            motion: None,
        }
    }
}

impl Appearance {
    pub fn from_look(ui: &Look) -> Appearance {
        let kept = Appearance::default();
        let motion = match ui.motion.as_deref() {
            Some("reduce") => Some(true),
            Some("full") => Some(false),
            _ => None,
        };
        Appearance {
            mode: ui
                .mode
                .as_deref()
                .and_then(Mode::from_word)
                .unwrap_or(kept.mode),
            dark: Scheme::pick(ui.dark_theme.as_deref().unwrap_or_default(), true)
                .id
                .into(),
            light: Scheme::pick(ui.light_theme.as_deref().unwrap_or_default(), false)
                .id
                .into(),
            motion,
        }
    }

    pub fn to_look(&self) -> Look {
        Look {
            mode: Some(self.mode.word().to_string()),
            dark_theme: Some(self.dark.clone()),
            light_theme: Some(self.light.clone()),
            motion: self
                .motion
                .map(|reduce| if reduce { "reduce" } else { "full" }.to_string()),
            ..Look::default()
        }
    }

    pub fn reduced_motion(&self, system: bool) -> bool {
        self.motion.unwrap_or(system)
    }

    pub fn of_side(&self, dark: bool) -> &'static Scheme {
        Scheme::pick(if dark { &self.dark } else { &self.light }, dark)
    }

    pub fn shown(&self, system: Option<egui::Theme>) -> &'static Scheme {
        self.of_side(self.mode.is_dark(system))
    }

    #[must_use]
    pub fn with_theme(&self, dark: bool, id: &str) -> Appearance {
        let mut next = self.clone();
        if dark {
            next.dark = id.into();
        } else {
            next.light = id.into();
        }
        next
    }
}

#[cfg(target_os = "macos")]
pub fn system_reduced_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn system_reduced_motion() -> bool {
    false
}

#[derive(Default)]
pub struct AppearanceState {
    pub look: Appearance,
    pub system_reduced_motion: bool,
    was_focused: Option<bool>,
    loaded: bool,
    read_failed: Option<String>,
    refusal: Option<String>,
    reading: Option<Receiver<Result<Appearance, String>>>,
    keeping: Option<(Appearance, Receiver<Result<String, String>>)>,
}

impl AppearanceState {
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.reading = Some(prw.look());
        }
    }

    pub fn retry(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            return;
        }
        self.read_failed = None;
        self.read(prw);
    }

    pub fn keep(&mut self, next: Appearance, prw: &dyn Prw) {
        if self.keeping.is_some() || next == self.look {
            return;
        }
        self.refusal = None;
        let before = std::mem::replace(&mut self.look, next.clone());
        self.keeping = Some((before, prw.keep_look(next)));
    }

    pub fn poll(&mut self) {
        if let Some(rx) = self.reading.take() {
            match Reading::recv(&rx, "Reading appearance") {
                Some(Ok(look)) => {
                    if self.keeping.is_none() {
                        self.look = look;
                    }
                    self.loaded = true;
                    self.read_failed = None;
                }
                Some(Err(why)) => self.read_failed = Some(why),
                None => self.reading = Some(rx),
            }
        }
        if let Some((before, rx)) = self.keeping.take() {
            match Reading::recv(&rx, "Keeping the look") {
                Some(Ok(_)) => {}
                Some(Err(why)) => {
                    self.look = before;
                    self.refusal = Some(why);
                }
                None => self.keeping = Some((before, rx)),
            }
        }
    }

    pub fn refresh_system_motion(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.viewport().focused);
        if self.was_focused.is_none() || (focused == Some(true) && self.was_focused != Some(true)) {
            self.system_reduced_motion = system_reduced_motion();
        }
        self.was_focused = Some(focused.unwrap_or(false));
    }

    pub fn apply(&self, ctx: &Context) {
        let reduced = self.look.reduced_motion(self.system_reduced_motion);
        if theme::reduced_motion(ctx) != reduced {
            theme::set_reduced_motion(ctx, reduced);
        }
        if !self.loaded && self.keeping.is_none() {
            return;
        }
        let scheme = self.look.shown(ctx.system_theme());
        if *theme::tokens(ctx) != *scheme.palette {
            theme::install(ctx, scheme.palette);
            ctx.request_repaint();
        }
    }
}

pub struct AppearanceSection<'a> {
    pub settings: &'a mut SettingsState,
}

impl AppearanceSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let state = &self.settings.appearance;
        if let Some(why) = &state.refusal {
            ui.label(RichText::new(why.as_str()).color(t.red));
            ui.add_space(theme::ROW_GAP);
        }
        if let (false, Some(why)) = (state.loaded, &state.read_failed) {
            let why = why.clone();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Could not read your appearance settings").color(t.red))
                    .on_hover_text(why);
                if widgets::link(ui, "Try again", false).clicked() {
                    asks.push(SettingsAsk::ReadLook);
                }
            });
            ui.add_space(theme::ROW_GAP);
        }
        let busy = state.keeping.is_some();
        let look = state.look.clone();
        let system_motion = state.system_reduced_motion;
        ui.add_enabled_ui(!busy, |ui| {
            if let Some(mode) = Self::mode(ui, look.mode) {
                asks.push(SettingsAsk::KeepLook(Appearance {
                    mode,
                    ..look.clone()
                }));
            }
            ui.add_space(theme::ROW_GAP);
            for (dark, name) in [(true, "Dark theme"), (false, "Light theme")] {
                if let Some(id) = Self::theme(ui, name, look.of_side(dark), dark) {
                    asks.push(SettingsAsk::KeepLook(look.with_theme(dark, id)));
                }
                ui.add_space(theme::ROW_GAP);
            }
            if let Some(reduce) = Self::reduce_animations(ui, look.reduced_motion(system_motion)) {
                asks.push(SettingsAsk::KeepLook(Appearance {
                    motion: Some(reduce),
                    ..look.clone()
                }));
            }
            ui.add_space(theme::ROW_GAP);
        });
        ui.add_space(theme::SECTION_GAP);
        ui.label(
            RichText::new("A look, not a setting: a pick is kept as soon as you make it.")
                .color(t.muted),
        );
    }

    fn row(
        ui: &mut Ui,
        name: &str,
        draw: impl FnOnce(&mut Ui) -> Option<String>,
    ) -> Option<String> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        if let Some(left_w) =
            crate::settings::Settings::field_row_split(ui.available_width(), 240.0)
        {
            ui.horizontal(|ui| {
                let width = vec2(left_w, theme::ROW);
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(width, layout, |ui| {
                    ui.set_min_size(width);
                    ui.label(
                        RichText::new(name)
                            .font(theme::semibold(theme::BODY))
                            .color(t.text),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), draw)
                    .inner
            })
            .inner
        } else {
            ui.label(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            ui.add_space(theme::ROW_GAP);
            draw(ui)
        }
    }

    fn mode(ui: &mut Ui, shown: Mode) -> Option<Mode> {
        let words: Vec<&str> = Mode::ALL.iter().map(|mode| mode.label()).collect();
        let picked = Self::row(ui, "Mode", |ui| {
            controls::dropdown_with(
                ui,
                "Mode",
                shown.label(),
                &words,
                &[],
                Some("System follows the look of your system"),
                &Barred::default(),
            )
        })?;
        Mode::ALL.into_iter().find(|mode| mode.label() == picked)
    }

    fn theme(ui: &mut Ui, name: &str, shown: &Scheme, dark: bool) -> Option<&'static str> {
        let t = theme::tokens(ui.ctx());
        let names: Vec<&str> = Scheme::of_side(dark).map(|scheme| scheme.name).collect();
        let picked = Self::row(ui, name, |ui| {
            let picked = controls::dropdown_with(
                ui,
                name,
                shown.name,
                &names,
                &[],
                None,
                &Barred::default(),
            );
            Self::swatch(ui, shown);
            ui.label(RichText::new(shown.source).color(t.faint));
            picked
        })?;
        Scheme::of_side(dark)
            .find(|scheme| scheme.name == picked)
            .map(|scheme| scheme.id)
    }

    fn reduce_animations(ui: &mut Ui, shown: bool) -> Option<bool> {
        let t = theme::tokens(ui.ctx());
        let total = ui.available_width().max(260.0);
        let right_reserve = ui.spacing().icon_width + theme::SECTION_GAP;
        let mut label_id = ui.scope_id();
        let mut label_clicked = false;
        let mut on = shown;
        let box_changed = if let Some(left_w) =
            crate::settings::Settings::field_row_split(total, right_reserve)
        {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(left_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(left_w);
                        ui.horizontal(|ui| {
                            let label = crate::fieldssection::FieldsSection::checkbox_label(
                                ui,
                                "Reduce animations",
                                true,
                            );
                            label_id = label.id;
                            label_clicked = label.clicked();
                            crate::fieldssection::FieldsSection::info_icon(
                                ui,
                                "Reduce animations",
                                "Not set, it follows Reduce motion in macOS.",
                            );
                        });
                        ui.label(RichText::new("Stills what moves in the window.").color(t.muted));
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let res = controls::checkbox(ui, &mut on, "");
                    res.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::accesskit::Role::CheckBox,
                            ui.is_enabled(),
                            on,
                            "Reduce animations",
                        )
                    });
                    res.labelled_by(label_id).changed()
                })
                .inner
            })
            .inner
        } else {
            ui.horizontal(|ui| {
                let label = crate::fieldssection::FieldsSection::checkbox_label(
                    ui,
                    "Reduce animations",
                    true,
                );
                label_id = label.id;
                label_clicked = label.clicked();
                crate::fieldssection::FieldsSection::info_icon(
                    ui,
                    "Reduce animations",
                    "Not set, it follows Reduce motion in macOS.",
                );
            });
            ui.label(RichText::new("Stills what moves in the window.").color(t.muted));
            ui.add_space(theme::ROW_GAP);
            let res = controls::checkbox(ui, &mut on, "");
            res.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::accesskit::Role::CheckBox,
                    ui.is_enabled(),
                    on,
                    "Reduce animations",
                )
            });
            res.labelled_by(label_id).changed()
        };
        if label_clicked && !box_changed {
            on = !on;
        }
        (box_changed || label_clicked).then_some(on)
    }

    fn swatch(ui: &mut Ui, scheme: &Scheme) {
        let p = scheme.palette;
        let (rect, response) = ui.allocate_exact_size(theme::SWATCH, Sense::hover());
        response.on_hover_text(format!("{} colours", scheme.name));
        let painter = ui.painter();
        painter.rect(
            rect,
            theme::corner(),
            p.bg,
            egui::Stroke::new(theme::KIT_STROKE, p.hair),
            egui::StrokeKind::Inside,
        );
        let dots = [p.text, p.blue, p.green, p.amber, p.red];
        let step = rect.width() / (dots.len().to_f32().unwrap_or_default() + 1.0);
        for (i, colour) in dots.into_iter().enumerate() {
            let at = egui::pos2(
                rect.left() + step * (i.to_f32().unwrap_or_default() + 1.0),
                rect.center().y,
            );
            painter.circle_filled(at, theme::SWATCH_DOT, colour);
        }
    }
}
