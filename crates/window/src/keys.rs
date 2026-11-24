// The window's actions and their keys: one table, read by every part (the maintainer, 2026-11-20). `KEYS` holds the
// defaults; `KeyTable` is the table in use, the defaults with the keys `prw` keeps over them (Settings › Keys changes
// them). Cmd is for macOS, Ctrl for Windows and Linux: egui's `COMMAND` is the one that fits the system.
use eframe::egui::os::OperatingSystem;
use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// What a key can do in the window
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Check everything now, as the page's Check now does
    CheckNow,
    /// Show the next view, or the next tool of the slot in use, wrapping round
    NextTab,
    /// Show the nth view or tool, from 1
    Tab(u8),
    /// Open the search popup on everything: actions, settings, PRs and tickets
    Search,
    /// Open the search popup on PRs and tickets only
    SearchWork,
    /// Open the search popup on what the pane in use holds
    Find,
}

impl Act {
    /// The name `prw` keeps this action's key under (`check-now`, `tab-3`)
    pub fn id(self) -> String {
        match self {
            Act::CheckNow => "check-now".into(),
            Act::NextTab => "next-tab".into(),
            Act::Tab(n) => format!("tab-{n}"),
            Act::Search => "search".into(),
            Act::SearchWork => "search-work".into(),
            Act::Find => "find".into(),
        }
    }

    /// The words Settings › Keys lists it by
    pub fn label(self) -> String {
        match self {
            Act::CheckNow => "Check now".into(),
            Act::NextTab => "Next view or tool".into(),
            Act::Tab(n) => format!("Show view or tool {n}"),
            Act::Search => "Search".into(),
            Act::SearchWork => "Search PRs and tickets".into(),
            Act::Find => "Find in this pane".into(),
        }
    }

    /// Whether the action opens the search popup, which the popup does not list
    pub fn opens_search(self) -> bool {
        matches!(self, Act::Search | Act::SearchWork | Act::Find)
    }

    /// The action `prw` keeps under `id`; none for a name the table does not hold
    pub fn from_id(id: &str) -> Option<Act> {
        KEYS.iter().map(|(act, _)| *act).find(|act| act.id() == id)
    }
}

/// Each action with its default key, each once
pub const KEYS: &[(Act, KeyboardShortcut)] = &[
    (
        Act::CheckNow,
        KeyboardShortcut::new(Modifiers::COMMAND, Key::R),
    ),
    (
        Act::Search,
        KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::P),
    ),
    (
        Act::SearchWork,
        KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::F),
    ),
    (Act::Find, KeyboardShortcut::new(Modifiers::COMMAND, Key::F)),
    (
        Act::NextTab,
        KeyboardShortcut::new(Modifiers::CTRL, Key::Tab),
    ),
    (
        Act::Tab(1),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num1),
    ),
    (
        Act::Tab(2),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num2),
    ),
    (
        Act::Tab(3),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num3),
    ),
    (
        Act::Tab(4),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num4),
    ),
    (
        Act::Tab(5),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num5),
    ),
    (
        Act::Tab(6),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num6),
    ),
    (
        Act::Tab(7),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num7),
    ),
    (
        Act::Tab(8),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num8),
    ),
    (
        Act::Tab(9),
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Num9),
    ),
];

/// A key as the text `prw` keeps (`Cmd+K`), the same on every system: Cmd (egui's `COMMAND`), Ctrl, Alt, Shift in that
/// order, then the key's name. A key needs Cmd, Ctrl or Alt, so typing in a field never runs an action.
pub struct Shortcut;

impl Shortcut {
    const MODIFIERS: [(&'static str, Modifiers); 4] = [
        ("Cmd", Modifiers::COMMAND),
        ("Ctrl", Modifiers::CTRL),
        ("Alt", Modifiers::ALT),
        ("Shift", Modifiers::SHIFT),
    ];

    /// The text of a shortcut
    pub fn text(shortcut: &KeyboardShortcut) -> String {
        let held = shortcut.modifiers;
        let on = [
            held.command || held.mac_cmd,
            held.ctrl,
            held.alt,
            held.shift,
        ];
        let mut parts: Vec<&str> = Self::MODIFIERS
            .iter()
            .zip(on)
            .filter(|(_, on)| *on)
            .map(|((name, _), _)| *name)
            .collect();
        parts.push(shortcut.logical_key.name());
        parts.join("+")
    }

    /// The shortcut a text names; none when it does not read (a name `egui` does not know, no Cmd, Ctrl or Alt)
    pub fn parse(text: &str) -> Option<KeyboardShortcut> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let key = Key::from_name(parts.pop()?)?;
        let mut modifiers = Modifiers::NONE;
        for part in parts {
            let (_, modifier) = Self::MODIFIERS.iter().find(|(name, _)| *name == part)?;
            modifiers |= *modifier;
        }
        Self::counts(modifiers).then(|| KeyboardShortcut::new(modifiers, key))
    }

    /// The shortcut a press is: `egui` gives Cmd as `mac_cmd` and `command` on macOS, and Ctrl as `ctrl` and `command`
    /// elsewhere, and both are stored as Cmd. None for a press with no Cmd, Ctrl or Alt, or of a key that would not
    /// read back.
    pub fn from_press(modifiers: Modifiers, key: Key) -> Option<KeyboardShortcut> {
        let own = Modifiers {
            command: modifiers.command || modifiers.mac_cmd,
            ctrl: modifiers.ctrl && (modifiers.mac_cmd || !modifiers.command),
            alt: modifiers.alt,
            shift: modifiers.shift,
            mac_cmd: false,
        };
        (Self::counts(own) && Key::from_name(key.name()) == Some(key))
            .then(|| KeyboardShortcut::new(own, key))
    }

    /// `shortcut` as `os` holds it. A Mac has two keys, Cmd and Ctrl. Windows and Linux have one: `egui` calls it
    /// `command` and sets `ctrl` with it on a press, so a Ctrl there is a Cmd, and a Ctrl+Tab written on a Mac is the
    /// Cmd+Tab of a PC.
    pub fn held_on(os: OperatingSystem, shortcut: KeyboardShortcut) -> KeyboardShortcut {
        if os.is_mac() {
            return shortcut;
        }
        let held = shortcut.modifiers;
        let modifiers = Modifiers {
            command: held.command || held.ctrl,
            ctrl: false,
            ..held
        };
        KeyboardShortcut::new(modifiers, shortcut.logical_key)
    }

    /// Whether the modifiers hold Cmd, Ctrl or Alt
    fn counts(modifiers: Modifiers) -> bool {
        modifiers.command || modifiers.ctrl || modifiers.alt
    }
}

/// The keys in use on one system: each action with its key, or none. Every key in it is held as the system holds it
/// (`Shortcut::held_on`), so two spellings of one key are never two keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyTable {
    os: OperatingSystem,
    rows: Vec<(Act, Option<KeyboardShortcut>)>,
}

impl Default for KeyTable {
    fn default() -> Self {
        Self::defaults()
    }
}

impl KeyTable {
    /// Every action on its default key, on the system this runs on
    pub fn defaults() -> Self {
        Self::defaults_on(OperatingSystem::from_target_os())
    }

    /// Every action on its default key, on `os`
    pub fn defaults_on(os: OperatingSystem) -> Self {
        KeyTable {
            os,
            rows: KEYS
                .iter()
                .map(|(act, key)| (*act, Some(Shortcut::held_on(os, *key))))
                .collect(),
        }
    }

    /// The defaults with the keys `prw` keeps over them (action name to key text, `""` for no key). A name the table does
    /// not hold, or a text that does not read, leaves the default.
    pub fn from_kept(kept: &BTreeMap<String, String>) -> Self {
        Self::from_kept_on(OperatingSystem::from_target_os(), kept)
    }

    /// `from_kept` on `os`: a text written on another system reads as the key it is here
    pub fn from_kept_on(os: OperatingSystem, kept: &BTreeMap<String, String>) -> Self {
        let mut table = Self::defaults_on(os);
        for (id, text) in kept {
            let Some(act) = Act::from_id(id) else {
                continue;
            };
            if text.is_empty() {
                table = table.with(act, None);
            } else if let Some(key) = Shortcut::parse(text) {
                table = table.with(act, Some(key));
            }
        }
        table
    }

    /// The default key of an action
    pub fn default_of(&self, act: Act) -> Option<KeyboardShortcut> {
        KEYS.iter()
            .find(|(held, _)| *held == act)
            .map(|(_, key)| Shortcut::held_on(self.os, *key))
    }

    /// The actions, in the table's order
    pub fn acts(&self) -> impl Iterator<Item = Act> + '_ {
        self.rows.iter().map(|(act, _)| *act)
    }

    /// The key an action has now
    pub fn key_of(&self, act: Act) -> Option<KeyboardShortcut> {
        self.rows
            .iter()
            .find(|(held, _)| *held == act)
            .and_then(|(_, key)| *key)
    }

    /// The action that has `key` now
    pub fn holder(&self, key: &KeyboardShortcut) -> Option<Act> {
        let key = Some(Shortcut::held_on(self.os, *key));
        self.rows
            .iter()
            .find(|(_, held)| *held == key)
            .map(|(act, _)| *act)
    }

    /// The table with `act` on `key` (none: no key). The action that held the key loses it, so no key is on two actions.
    pub fn with(&self, act: Act, key: Option<KeyboardShortcut>) -> KeyTable {
        let key = key.map(|key| Shortcut::held_on(self.os, key));
        KeyTable {
            os: self.os,
            rows: self
                .rows
                .iter()
                .map(|(held, now)| match (*held == act, key) {
                    (true, _) => (*held, key),
                    (false, Some(_)) if *now == key => (*held, None),
                    _ => (*held, *now),
                })
                .collect(),
        }
    }

    /// The table with `act` back on its default key
    pub fn reset(&self, act: Act) -> KeyTable {
        self.with(act, self.default_of(act))
    }

    /// Whether `act` has its default key
    pub fn is_default(&self, act: Act) -> bool {
        self.key_of(act) == self.default_of(act)
    }

    /// What differs from the defaults, as `prw` keeps it: action name to key text, `""` for no key
    pub fn kept(&self) -> BTreeMap<String, String> {
        self.rows
            .iter()
            .filter(|(act, key)| *key != self.default_of(*act))
            .map(|(act, key)| {
                (
                    act.id(),
                    key.as_ref().map(Shortcut::text).unwrap_or_default(),
                )
            })
            .collect()
    }

    /// The actions with a key, the keys with more modifiers first: `egui` matches a key whatever Shift and Alt are down,
    /// so Cmd+Shift+K must be asked before Cmd+K or it would run both. On a Mac a Cmd+K or Ctrl+K also matches a
    /// Cmd+Ctrl+K press, so the key with both Cmd and Ctrl goes before them too.
    fn bound(&self) -> Vec<(Act, KeyboardShortcut)> {
        let mut bound: Vec<(Act, KeyboardShortcut)> = self
            .rows
            .iter()
            .filter_map(|(act, key)| key.map(|key| (*act, key)))
            .collect();
        bound.sort_by_key(|(_, key)| {
            let held = key.modifiers;
            Reverse(u8::from(held.shift) + u8::from(held.alt) + u8::from(held.command && held.ctrl))
        });
        bound
    }
}

/// The table, read for one frame
pub struct Keys;

impl Keys {
    /// Whether a double tap of Shift ended in this frame. Asked before `pressed`, which uses up the key events this
    /// reads.
    pub fn double_shift(ctx: &Context, shift: &mut DoubleShift) -> bool {
        ctx.input(|input| {
            let other_input = input.events.iter().any(DoubleShift::spoils);
            shift.frame(input.time, input.modifiers.shift, other_input)
        })
    }

    /// The actions whose key was pressed this frame; a key it names is used up, so no widget sees it
    pub fn pressed(ctx: &Context, table: &KeyTable) -> Vec<Act> {
        ctx.input_mut(|input| {
            table
                .bound()
                .into_iter()
                .filter(|(_, shortcut)| input.consume_shortcut(shortcut))
                .map(|(act, _)| act)
                .collect()
        })
    }
}

/// How long after the first Shift tap the second one may end, in seconds
const DOUBLE_SHIFT: f64 = 0.4;

/// A double tap of Shift: `egui` sends no key event for Shift alone, so it is read from the modifiers each frame. A
/// tap is a Shift pressed and let go with no other input between (a key, a mouse press or a wheel move: Shift held for
/// a click or a side scroll is no tap); two taps that end within `DOUBLE_SHIFT` are a double.
#[derive(Clone, Copy, Debug, Default)]
pub struct DoubleShift {
    released_at: Option<f64>,
    spoiled: bool,
    held: bool,
}

impl DoubleShift {
    /// Whether an event is input other than Shift alone, which makes a Shift around it no tap
    pub fn spoils(event: &Event) -> bool {
        matches!(
            event,
            Event::Key { pressed: true, .. }
                | Event::PointerButton { pressed: true, .. }
                | Event::MouseWheel { .. }
        )
    }

    /// One frame: the time, whether Shift is down, and whether input other than Shift (see `spoils`) came in it. True
    /// in the frame the second tap ends.
    pub fn frame(&mut self, now: f64, shift: bool, other_input: bool) -> bool {
        if other_input {
            self.spoiled = true;
            self.released_at = None;
        }
        match (shift, self.held) {
            (true, false) => {
                self.held = true;
                self.spoiled = other_input;
                false
            }
            (false, true) => {
                self.held = false;
                !self.spoiled && self.tapped(now)
            }
            _ => false,
        }
    }

    /// A tap ended: true when it is the second of a double, else it is the first of the next
    fn tapped(&mut self, now: f64) -> bool {
        match self.released_at.take() {
            Some(first) if now - first <= DOUBLE_SHIFT => true,
            _ => {
                self.released_at = Some(now);
                false
            }
        }
    }
}
