use crate::keys::{Act, KeyTable, Shortcut};
use crate::prw::Prw;
use crate::reading::Reading;
use crate::settings::{Settings, SettingsAsk, SettingsState};
use eframe::egui::{
    accesskit::Role, vec2, Align, Context, Event, Key, KeyboardShortcut, Label, Layout, Modifiers,
    RichText, Ui, WidgetInfo,
};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::parts;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

const NEEDS: &str = "A key needs Cmd, Ctrl or Alt.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Move {
    act: Act,
    key: KeyboardShortcut,
    from: Act,
}

#[derive(Default)]
pub struct KeysState {
    pub table: KeyTable,
    loaded: bool,
    read_failed: Option<String>,
    recording: Option<Act>,
    asking: Option<Move>,
    said: Option<&'static str>,
    refusal: Option<String>,
    drawn: bool,
    reading: Option<Receiver<Result<BTreeMap<String, String>, String>>>,
    keeping: Option<(KeyTable, Receiver<Result<String, String>>)>,
}

impl KeysState {
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.read_failed = None;
            self.reading = Some(prw.keys());
        }
    }

    pub fn read_unloaded(&mut self, prw: &dyn Prw) {
        if !self.loaded {
            self.read(prw);
        }
    }

    pub fn keep(&mut self, kept: BTreeMap<String, String>, prw: &dyn Prw) {
        if self.keeping.is_some() {
            return;
        }
        self.refusal = None;
        self.asking = None;
        self.said = None;
        self.recording = None;
        let next = KeyTable::from_kept(&kept);
        self.keeping = Some((next, prw.keep_keys(kept)));
    }

    pub fn poll(&mut self) {
        if let Some(rx) = self.reading.take() {
            match Reading::recv(&rx, "Reading the keys") {
                Some(Ok(kept)) => {
                    self.table = KeyTable::from_kept(&kept);
                    self.loaded = true;
                    self.read_failed = None;
                }
                Some(Err(why)) => self.read_failed = Some(why),
                None => self.reading = Some(rx),
            }
        }
        if let Some((next, rx)) = self.keeping.take() {
            match Reading::recv(&rx, "Keeping the keys") {
                Some(Ok(_)) => self.table = next,
                Some(Err(why)) => self.refusal = Some(why),
                None => self.keeping = Some((next, rx)),
            }
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn begin_frame(&mut self) {
        self.drawn = false;
    }

    pub fn finish_frame(&mut self) {
        if !self.drawn {
            self.recording = None;
            self.asking = None;
            self.said = None;
        }
    }

    fn take_press(ctx: &Context) -> Option<(Modifiers, Key)> {
        ctx.input_mut(|input| {
            let at = input
                .events
                .iter()
                .position(|event| matches!(event, Event::Key { pressed: true, .. }))?;
            match input.events.remove(at) {
                Event::Key { key, modifiers, .. } => Some((modifiers, key)),
                _ => None,
            }
        })
    }

    fn record(&mut self, ctx: &Context, act: Act, asks: &mut Vec<SettingsAsk>) {
        let Some((modifiers, key)) = Self::take_press(ctx) else {
            return;
        };
        if key == Key::Escape && modifiers.is_none() {
            self.recording = None;
            self.said = None;
            return;
        }
        match Shortcut::from_press(modifiers, key) {
            Some(shortcut) => {
                self.recording = None;
                self.said = None;
                self.want(act, Some(shortcut), asks);
            }
            None => self.said = Some(NEEDS),
        }
    }

    fn want(&mut self, act: Act, key: Option<KeyboardShortcut>, asks: &mut Vec<SettingsAsk>) {
        if self.table.key_of(act) == key {
            return;
        }
        let holder = key
            .as_ref()
            .and_then(|key| self.table.holder(key))
            .filter(|from| *from != act);
        match (key, holder) {
            (Some(key), Some(from)) => self.asking = Some(Move { act, key, from }),
            _ => asks.push(SettingsAsk::KeepKeys(self.table.with(act, key).kept())),
        }
    }
}

pub struct KeysSection<'a> {
    pub settings: &'a mut SettingsState,
    pub tabs: crate::keys::TabNames,
}

impl KeysSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let keys = &mut self.settings.keys;
        keys.drawn = true;
        if !keys.loaded {
            match &keys.read_failed {
                Some(why) => {
                    ui.label(RichText::new(why.as_str()).color(t.red));
                    ui.add_space(theme::ROW_GAP);
                    if controls::plain_button(
                        ui,
                        Icon::Refresh.image(theme::ICON),
                        "Retry",
                        Kind::Plain,
                    )
                    .clicked()
                    {
                        asks.push(SettingsAsk::ReadKeys);
                    }
                }
                None => Settings::busy(ui, "Reading keys…"),
            }
            return;
        }
        if let Some(act) = keys.recording {
            keys.record(ui.ctx(), act, asks);
        }
        if let Some(why) = &keys.refusal {
            ui.label(RichText::new(why.as_str()).color(t.red));
            ui.add_space(theme::ROW_GAP);
        }

        let busy = keys.keeping.is_some();
        let acts: Vec<Act> = keys.table.acts().collect();
        let all_default = acts.iter().all(|act| keys.table.is_default(*act));
        let reset_all = ui.add_enabled_ui(!busy && !all_default, |ui| {
            controls::plain_button(
                ui,
                Icon::Refresh.image(theme::ICON),
                "Reset all to default",
                Kind::Plain,
            )
        });
        if reset_all.inner.clicked() {
            keys.recording = None;
            keys.asking = None;
            asks.push(SettingsAsk::KeepKeys(BTreeMap::new()));
        }
        ui.add_space(theme::SECTION_BREAK);

        let names = Self::names_width(ui, &acts, &self.tabs);
        for act in acts {
            Self::row(ui, keys, act, &self.tabs, names, busy, asks);
            ui.add_space(theme::ROW_GAP);
        }
        if busy {
            Settings::busy(ui, "Keeping the keys…");
        }
    }

    fn names_width(ui: &Ui, acts: &[Act], tabs: &crate::keys::TabNames) -> f32 {
        let font = theme::regular(theme::BODY);
        acts.iter()
            .map(|act| parts::text_width(ui.ctx(), &act.label(tabs), font.clone()).ceil())
            .fold(theme::KEY_LABEL_WIDTH, f32::max)
    }

    fn row(
        ui: &mut Ui,
        keys: &mut KeysState,
        act: Act,
        tabs: &crate::keys::TabNames,
        names: f32,
        busy: bool,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        let recording = keys.recording == Some(act);
        let key = keys.table.key_of(act);
        let gap = ui.spacing().item_spacing.x;
        let has_reset = !keys.table.is_default(act);
        let reset_w = if has_reset {
            parts::text_width(ui.ctx(), "Reset", theme::regular(theme::BODY)) + gap
        } else {
            0.0
        };
        let face_w = theme::KEY_FACE_WIDTH + gap;
        let label_w = (ui.available_width() - face_w - reset_w).clamp(theme::STEP_NAME_MIN, names);
        ui.horizontal(|ui| {
            let name = Layout::left_to_right(Align::Center);
            let width = vec2(label_w, theme::ROW);
            ui.allocate_ui_with_layout(width, name, |ui| {
                ui.set_max_width(label_w);
                ui.set_min_size(width);
                let text = act.label(tabs);
                let label = ui.add(Label::new(RichText::new(&text).color(t.text)).truncate());
                if label_w < names {
                    widgets::tooltip(label, &text);
                }
            });
            let (face, colour) = match (recording, key) {
                (true, _) => ("Press a key…".to_string(), t.blue),
                (false, Some(key)) => (ui.ctx().format_shortcut(&key), t.text),
                (false, None) => ("No key".to_string(), t.muted),
            };
            let button = controls::key_face(face, colour, recording);
            let pressed = ui.add_enabled(!busy, button);
            pressed.widget_info(|| {
                WidgetInfo::labeled(Role::Button, !busy, format!("Key of {}", act.label(tabs)))
            });
            if pressed.clicked() {
                keys.recording = (!recording).then_some(act);
                keys.asking = None;
                keys.said = None;
            } else if recording
                && !pressed.contains_pointer()
                && ui.input(|input| input.pointer.any_pressed())
            {
                keys.recording = None;
                keys.said = None;
            }
            if !keys.table.is_default(act) {
                let reset = ui.add_enabled_ui(!busy, |ui| widgets::link(ui, "Reset", false));
                reset.inner.widget_info(|| {
                    WidgetInfo::labeled(Role::Link, !busy, format!("Reset {}", act.label(tabs)))
                });
                if reset.inner.clicked() {
                    keys.recording = None;
                    keys.want(act, keys.table.default_of(act), asks);
                }
            }
        });
        if let Some(ask) = keys.asking.filter(|ask| ask.act == act) {
            Self::question(ui, keys, ask, tabs, asks);
        }
        if let (true, Some(said)) = (recording, keys.said) {
            ui.label(RichText::new(said).color(t.red));
        }
    }

    fn question(
        ui: &mut Ui,
        keys: &mut KeysState,
        ask: Move,
        tabs: &crate::keys::TabNames,
        asks: &mut Vec<SettingsAsk>,
    ) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            let key = ui.ctx().format_shortcut(&ask.key);
            let words = format!("{key} is the key of {}.", ask.from.label(tabs));
            ui.label(RichText::new(words).color(t.amber));
            if widgets::link(ui, "Move it here", false).clicked() {
                keys.asking = None;
                asks.push(SettingsAsk::KeepKeys(
                    keys.table.with(ask.act, Some(ask.key)).kept(),
                ));
            }
            if widgets::link(ui, "Cancel", false).clicked() {
                keys.asking = None;
            }
        });
    }
}
