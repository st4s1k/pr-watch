use crate::prw::Prw;
use crate::settings::{SettingsAsk, SettingsState};
use eframe::egui::{self, vec2, Context, RichText, Sense, Ui};
use num_traits::ToPrimitive;
use prw_ui::controls::{self, Barred};
use prw_ui::theme;
use prw_ui::themes::{Mode, Scheme};
use prw_ui::widgets;
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub mode: Mode,
    pub dark: String,
    pub light: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            mode: Mode::System,
            dark: Scheme::default_for(true).id.into(),
            light: Scheme::default_for(false).id.into(),
        }
    }
}

impl Appearance {
    pub fn parse(body: &str) -> Result<Appearance, serde_json::Error> {
        let answer: Value = serde_json::from_str(body)?;
        let ui = &answer["ui"];
        let word = |key: &str| ui[key].as_str().unwrap_or_default();
        let kept = Appearance::default();
        Ok(Appearance {
            mode: Mode::from_word(word("mode")).unwrap_or(kept.mode),
            dark: Scheme::pick(word("darkTheme"), true).id.into(),
            light: Scheme::pick(word("lightTheme"), false).id.into(),
        })
    }

    pub fn body(&self) -> Value {
        json!({"mode": self.mode.word(), "darkTheme": self.dark, "lightTheme": self.light})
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

#[derive(Default)]
pub struct AppearanceState {
    pub look: Appearance,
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
            match rx.try_recv() {
                Ok(Ok(look)) => {
                    if self.keeping.is_none() {
                        self.look = look;
                    }
                    self.loaded = true;
                    self.read_failed = None;
                }
                Ok(Err(why)) => self.read_failed = Some(why),
                Err(TryRecvError::Empty) => self.reading = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    self.read_failed = Some("Reading the look ended without an answer".into());
                }
            }
        }
        if let Some((before, rx)) = self.keeping.take() {
            match rx.try_recv() {
                Ok(Ok(_)) => {}
                Ok(Err(why)) => {
                    self.look = before;
                    self.refusal = Some(why);
                }
                Err(TryRecvError::Empty) => self.keeping = Some((before, rx)),
                Err(TryRecvError::Disconnected) => {
                    self.look = before;
                    self.refusal = Some("Keeping the look ended without an answer".into());
                }
            }
        }
    }

    pub fn apply(&self, ctx: &Context) {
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
            ui.label(RichText::new(why.as_str()).color(t.red));
            ui.add_space(theme::ROW_GAP);
        }
        let busy = state.keeping.is_some();
        let look = state.look.clone();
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
        ui.horizontal(|ui| {
            let width = vec2(theme::KEY_LABEL_WIDTH, theme::ROW);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(width, layout, |ui| {
                ui.set_min_size(width);
                ui.label(RichText::new(name).color(t.text));
            });
            draw(ui)
        })
        .inner
    }

    fn chevron(ui: &Ui, rect: egui::Rect, open: bool) {
        widgets::caret(ui, rect.center(), open);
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
                Self::chevron,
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
                Self::chevron,
            );
            Self::swatch(ui, shown);
            ui.label(RichText::new(shown.source).color(t.faint));
            picked
        })?;
        Scheme::of_side(dark)
            .find(|scheme| scheme.name == picked)
            .map(|scheme| scheme.id)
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
