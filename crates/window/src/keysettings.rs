// The Keys section of Settings: every action of the window with its key. A click on a key records a new one (the first
// press with Cmd, Ctrl or Alt), a key another action holds asks before it moves, and Reset puts a default back. `prw`
// keeps only the keys that differ from the defaults (`Prw::keep_keys`); a look, so there is no Save and no Undo. The
// window reads them once at start and works with the defaults until they have come.
use crate::keys::{Act, KeyTable, Shortcut};
use crate::prw::Prw;
use crate::settings::{Settings, SettingsAsk, SettingsState};
use eframe::egui::{
    self, accesskit::Role, vec2, Align, Context, Event, Key, KeyboardShortcut, Layout, Modifiers,
    RichText, Ui, WidgetInfo,
};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What a recording that was not a key says, and keeps recording
const NEEDS: &str = "A key needs Cmd, Ctrl or Alt.";

/// A key another action holds, asked about before it moves to `act`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Move {
    act: Act,
    key: KeyboardShortcut,
    from: Act,
}

/// The keys in use, and what is going on with them: the read, the recording, the question, the keep in flight.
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
    /// Reads the changed keys from `prw`. One at a time: a second ask while one runs does nothing.
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.reading = Some(prw.keys());
        }
    }

    /// Reads again only while no read has landed, so a read that failed is tried once more at the next My PRs read
    pub fn read_unloaded(&mut self, prw: &dyn Prw) {
        if !self.loaded {
            self.read(prw);
        }
    }

    /// Keeps `kept` as the whole set of changed keys; the table takes it when `prw` has kept it, and keeps its last
    /// state when `prw` refuses.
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

    /// Takes the answers of the read and of the keep when they have come
    pub fn poll(&mut self) {
        if let Some(rx) = self.reading.take() {
            match rx.try_recv() {
                Ok(Ok(kept)) => {
                    self.table = KeyTable::from_kept(&kept);
                    self.loaded = true;
                    self.read_failed = None;
                }
                Ok(Err(why)) => self.read_failed = Some(why),
                Err(TryRecvError::Empty) => self.reading = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    self.read_failed = Some("Reading the keys ended without an answer".into());
                }
            }
        }
        if let Some((next, rx)) = self.keeping.take() {
            match rx.try_recv() {
                Ok(Ok(_)) => self.table = next,
                Ok(Err(why)) => self.refusal = Some(why),
                Err(TryRecvError::Empty) => self.keeping = Some((next, rx)),
                Err(TryRecvError::Disconnected) => {
                    self.refusal = Some("Keeping the keys ended without an answer".into());
                }
            }
        }
    }

    /// Whether a read or a keep is in flight
    pub fn is_busy(&self) -> bool {
        self.reading.is_some() || self.keeping.is_some()
    }

    /// Whether a key is being recorded: the table's keys do nothing meanwhile
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// The start of a frame: nothing has drawn the section yet
    pub fn begin_frame(&mut self) {
        self.drawn = false;
    }

    /// The end of a frame: a recording or a question of a section that was not drawn is dropped, or the keys would stay
    /// off with nobody to record
    pub fn finish_frame(&mut self) {
        if !self.drawn {
            self.recording = None;
            self.asking = None;
            self.said = None;
        }
    }

    /// The first key press of this frame, taken so no widget sees it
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

    /// Records the press of this frame on `act`: Escape stops, a key with no Cmd, Ctrl or Alt says what it needs and
    /// goes on, any other key is wanted on `act`.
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

    /// `act` on `key`: asked about first when another action holds the key, else sent to `prw` at once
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

/// Settings › Keys drawn over `SettingsState`.
pub struct KeysSection<'a> {
    pub settings: &'a mut SettingsState,
}

impl KeysSection<'_> {
    pub fn ui(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let keys = &mut self.settings.keys;
        keys.drawn = true;
        if !keys.loaded {
            match &keys.read_failed {
                Some(why) => {
                    ui.label(RichText::new(why.as_str()).color(t.red));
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
        ui.add_space(theme::KIT_SECTION_GAP);

        for act in acts {
            Self::row(ui, keys, act, busy, asks);
            ui.add_space(theme::ROW_GAP);
        }
        if busy {
            Settings::busy(ui, "Keeping the keys…");
        }
    }

    /// One action: its name, the face of its key, Reset when the key is not the default, and under it the question
    /// or the note that belongs to it
    fn row(ui: &mut Ui, keys: &mut KeysState, act: Act, busy: bool, asks: &mut Vec<SettingsAsk>) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let recording = keys.recording == Some(act);
        let key = keys.table.key_of(act);
        ui.horizontal(|ui| {
            let name = Layout::left_to_right(Align::Center);
            let width = vec2(theme::KEY_LABEL_WIDTH, theme::ROW);
            ui.allocate_ui_with_layout(width, name, |ui| {
                ui.set_min_size(width);
                ui.label(RichText::new(act.label()).color(t.text))
            });
            let (face, colour) = match (recording, key) {
                (true, _) => ("Press a key…".to_string(), t.blue),
                (false, Some(key)) => (ui.ctx().format_shortcut(&key), t.text),
                (false, None) => ("No key".to_string(), t.muted),
            };
            let button = egui::Button::new(RichText::new(face).color(colour))
                .min_size(vec2(theme::KEY_FACE_WIDTH, theme::ROW))
                .selected(recording);
            let pressed = ui.add_enabled(!busy, button);
            pressed.widget_info(|| {
                WidgetInfo::labeled(Role::Button, !busy, format!("Key of {}", act.label()))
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
                    WidgetInfo::labeled(Role::Link, !busy, format!("Reset {}", act.label()))
                });
                if reset.inner.clicked() {
                    keys.recording = None;
                    keys.want(act, keys.table.default_of(act), asks);
                }
            }
        });
        if let Some(ask) = keys.asking.filter(|ask| ask.act == act) {
            Self::question(ui, keys, ask, asks);
        }
        if let (true, Some(said)) = (recording, keys.said) {
            ui.label(RichText::new(said).color(t.red));
        }
    }

    /// "⌘R is the key of Check now.", with Move it here and Cancel
    fn question(ui: &mut Ui, keys: &mut KeysState, ask: Move, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            let key = ui.ctx().format_shortcut(&ask.key);
            let words = format!("{key} is the key of {}.", ask.from.label());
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
