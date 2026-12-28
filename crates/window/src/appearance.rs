use crate::framelayout::ChatTabSide;
use crate::prw::Prw;
use crate::reading::Reading;
use crate::settingrow::{Edges, SettingRow};
use crate::settings::{SettingsAsk, SettingsState};
use eframe::egui::{self, Context, RichText, Sense, Ui};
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

    pub fn saving(&self) -> bool {
        self.keeping.is_some()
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

const PICK_ROOM: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookRow {
    Mode,
    DarkTheme,
    LightTheme,
    ReduceAnimations,
    ChatTabs,
}

impl LookRow {
    pub const ALL: [LookRow; 5] = [
        LookRow::Mode,
        LookRow::DarkTheme,
        LookRow::LightTheme,
        LookRow::ReduceAnimations,
        LookRow::ChatTabs,
    ];

    pub fn name(self) -> &'static str {
        match self {
            LookRow::Mode => "Mode",
            LookRow::DarkTheme => "Dark theme",
            LookRow::LightTheme => "Light theme",
            LookRow::ReduceAnimations => "Reduce animations",
            LookRow::ChatTabs => "Chat tabs",
        }
    }

    fn search_words(self) -> &'static str {
        match self {
            LookRow::Mode => "mode light dark system appearance look",
            LookRow::DarkTheme => "dark theme appearance look",
            LookRow::LightTheme => "light theme appearance look",
            LookRow::ReduceAnimations => "reduce animations motion appearance look",
            LookRow::ChatTabs => "chat tabs vertical left right top appearance look",
        }
    }

    pub fn found(find: &str) -> impl Iterator<Item = LookRow> {
        let find = find.to_lowercase();
        Self::ALL.into_iter().filter(move |row| {
            find.split_whitespace()
                .all(|word| row.search_words().contains(word))
        })
    }
}

pub struct AppearanceSection<'a> {
    pub settings: &'a mut SettingsState,
    pub chat_tabs: ChatTabSide,
}

impl AppearanceSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, rows: &[LookRow], asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let state = &self.settings.appearance;
        if let Some(why) = &state.refusal {
            ui.label(RichText::new(why.as_str()).color(t.red));
            ui.add_space(theme::ROW_GAP);
        }
        if let (false, Some(why)) = (state.loaded, &state.read_failed) {
            let why = why.clone();
            ui.horizontal_wrapped(|ui| {
                let label =
                    ui.label(RichText::new("Could not read your appearance settings").color(t.red));
                widgets::tooltip(label, &why);
                if widgets::link(ui, "Try again", false).clicked() {
                    asks.push(SettingsAsk::ReadLook);
                }
            });
            ui.add_space(theme::ROW_GAP);
        }
        let busy = state.saving();
        let look = state.look.clone();
        let system_motion = state.system_reduced_motion;
        let chat_tabs = self.chat_tabs;
        for row in rows {
            if *row == LookRow::ChatTabs {
                if let Some(side) = Self::chat_tabs(ui, chat_tabs) {
                    asks.push(SettingsAsk::ChatTabs(side));
                }
            } else {
                ui.add_enabled_ui(!busy, |ui| {
                    if let Some(next) = Self::picked(ui, *row, &look, system_motion) {
                        asks.push(SettingsAsk::KeepLook(next));
                    }
                });
            }
            ui.add_space(theme::ROW_GAP);
        }
        ui.add_space(theme::SECTION_GAP);
        ui.label(
            RichText::new("A look, not a setting: a pick is kept as soon as you make it.")
                .color(t.muted),
        );
    }

    fn picked(
        ui: &mut Ui,
        row: LookRow,
        look: &Appearance,
        system_motion: bool,
    ) -> Option<Appearance> {
        match row {
            LookRow::Mode => Self::mode(ui, look.mode).map(|mode| Appearance {
                mode,
                ..look.clone()
            }),
            LookRow::DarkTheme => Self::theme(ui, row.name(), look.of_side(true), true)
                .map(|id| look.with_theme(true, id)),
            LookRow::LightTheme => Self::theme(ui, row.name(), look.of_side(false), false)
                .map(|id| look.with_theme(false, id)),
            LookRow::ReduceAnimations => {
                Self::reduce_animations(ui, look.reduced_motion(system_motion)).map(|reduce| {
                    Appearance {
                        motion: Some(reduce),
                        ..look.clone()
                    }
                })
            }
            LookRow::ChatTabs => None,
        }
    }

    fn chat_tabs(ui: &mut Ui, shown: ChatTabSide) -> Option<ChatTabSide> {
        let words: Vec<&str> = ChatTabSide::ALL.iter().map(|side| side.label()).collect();
        let picked = Self::row(ui, LookRow::ChatTabs.name(), |ui| {
            controls::dropdown_with(
                ui,
                LookRow::ChatTabs.name(),
                shown.label(),
                &words,
                &[],
                None,
                &Barred::default(),
            )
        })?;
        ChatTabSide::ALL
            .into_iter()
            .find(|side| side.label() == picked)
    }

    fn row(
        ui: &mut Ui,
        name: &str,
        draw: impl FnOnce(&mut Ui) -> Option<String>,
    ) -> Option<String> {
        SettingRow {
            room: PICK_ROOM,
            edges: Edges::DROPDOWN,
            ..SettingRow::field(name, "")
        }
        .show(ui, |_| {}, |ui, _, _| draw(ui))
        .control
    }

    fn mode(ui: &mut Ui, shown: Mode) -> Option<Mode> {
        let words: Vec<&str> = Mode::ALL.iter().map(|mode| mode.label()).collect();
        let picked = Self::row(ui, LookRow::Mode.name(), |ui| {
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
        let name = LookRow::ReduceAnimations.name();
        let mut on = shown;
        let more = format!(
            "Not set, it follows Reduce motion in {}.",
            prw_types::System::current().os_name()
        );
        let row = SettingRow {
            name,
            help: "Stills what moves in the window.",
            more: &more,
            presses: true,
            room: SettingRow::checkbox_room(ui),
            edges: Edges::default(),
        }
        .show(
            ui,
            |_| {},
            |ui, label, _| SettingRow::checkbox(ui, &mut on, name, label),
        );
        (row.control || row.pressed).then_some(!shown)
    }

    fn swatch(ui: &mut Ui, scheme: &Scheme) {
        let t = theme::tokens(ui.ctx());
        let p = scheme.palette;
        let (rect, response) = ui.allocate_exact_size(theme::SWATCH, Sense::hover());
        widgets::tooltip(response, &format!("{} colours", scheme.name));
        let painter = ui.painter();
        painter.rect(
            rect,
            theme::corner(),
            p.bg,
            egui::Stroke::new(theme::KIT_STROKE, t.raised_edge),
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
