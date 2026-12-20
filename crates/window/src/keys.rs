use crate::framelayout::{FrameLayout, TabTarget};
use eframe::egui::os::OperatingSystem;
use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabNames([Option<&'static str>; 9]);

impl TabNames {
    pub fn of(frame: &FrameLayout, jira_signed_in: bool) -> Self {
        let names = std::array::from_fn(|i| {
            let n = u8::try_from(i + 1).ok()?;
            match frame.nth_tab_target(n, jira_signed_in)? {
                TabTarget::View(view) => Some(view.pane().title()),
                TabTarget::Pane(pane) => Some(pane.title()),
            }
        });
        TabNames(names)
    }

    pub fn name(&self, n: u8) -> Option<&'static str> {
        usize::from(n)
            .checked_sub(1)
            .and_then(|i| self.0.get(i).copied().flatten())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    CheckNow,
    NextTab,
    Tab(u8),
    Search,
    SearchWork,
    Find,
    Ask,
}

impl Act {
    pub fn id(self) -> String {
        match self {
            Act::CheckNow => "check-now".into(),
            Act::NextTab => "next-tab".into(),
            Act::Tab(n) => format!("tab-{n}"),
            Act::Search => "search".into(),
            Act::SearchWork => "search-work".into(),
            Act::Find => "find".into(),
            Act::Ask => "ask".into(),
        }
    }

    pub fn label(self, tabs: &TabNames) -> String {
        match self {
            Act::CheckNow => "Check now".into(),
            Act::NextTab => "Next view or tool".into(),
            Act::Tab(n) => match tabs.name(n) {
                Some(title) => format!("Show {title}"),
                None => format!("Show view or tool {n}"),
            },
            Act::Search => "Search everything".into(),
            Act::SearchWork => "Search PRs and tickets".into(),
            Act::Find => "Find in this pane".into(),
            Act::Ask => "Ask".into(),
        }
    }

    pub fn opens_search(self) -> bool {
        matches!(self, Act::Search | Act::SearchWork | Act::Find)
    }

    pub fn from_id(id: &str) -> Option<Act> {
        KEYS.iter().map(|(act, _)| *act).find(|act| act.id() == id)
    }
}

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

pub struct Shortcut;

impl Shortcut {
    const MODIFIERS: [(&'static str, Modifiers); 4] = [
        ("Cmd", Modifiers::COMMAND),
        ("Ctrl", Modifiers::CTRL),
        ("Alt", Modifiers::ALT),
        ("Shift", Modifiers::SHIFT),
    ];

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

    fn counts(modifiers: Modifiers) -> bool {
        modifiers.command || modifiers.ctrl || modifiers.alt
    }
}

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
    pub fn defaults() -> Self {
        Self::defaults_on(OperatingSystem::from_target_os())
    }

    pub fn defaults_on(os: OperatingSystem) -> Self {
        KeyTable {
            os,
            rows: KEYS
                .iter()
                .map(|(act, key)| (*act, Some(Shortcut::held_on(os, *key))))
                .collect(),
        }
    }

    pub fn from_kept(kept: &BTreeMap<String, String>) -> Self {
        Self::from_kept_on(OperatingSystem::from_target_os(), kept)
    }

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

    pub fn default_of(&self, act: Act) -> Option<KeyboardShortcut> {
        KEYS.iter()
            .find(|(held, _)| *held == act)
            .map(|(_, key)| Shortcut::held_on(self.os, *key))
    }

    pub fn acts(&self) -> impl Iterator<Item = Act> + '_ {
        self.rows.iter().map(|(act, _)| *act)
    }

    pub fn key_of(&self, act: Act) -> Option<KeyboardShortcut> {
        self.rows
            .iter()
            .find(|(held, _)| *held == act)
            .and_then(|(_, key)| *key)
    }

    pub fn holder(&self, key: &KeyboardShortcut) -> Option<Act> {
        let key = Some(Shortcut::held_on(self.os, *key));
        self.rows
            .iter()
            .find(|(_, held)| *held == key)
            .map(|(act, _)| *act)
    }

    #[must_use]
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

    #[must_use]
    pub fn reset(&self, act: Act) -> KeyTable {
        self.with(act, self.default_of(act))
    }

    pub fn is_default(&self, act: Act) -> bool {
        self.key_of(act) == self.default_of(act)
    }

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

pub struct Keys;

impl Keys {
    pub fn double_shift(ctx: &Context, shift: &mut DoubleShift) -> bool {
        ctx.input(|input| {
            let other_input = input.events.iter().any(DoubleShift::spoils);
            shift.frame(input.time, input.modifiers.shift, other_input)
        })
    }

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

const DOUBLE_SHIFT: f64 = 0.4;

#[derive(Clone, Copy, Debug, Default)]
pub struct DoubleShift {
    released_at: Option<f64>,
    spoiled: bool,
    held: bool,
}

impl DoubleShift {
    pub fn spoils(event: &Event) -> bool {
        matches!(
            event,
            Event::Key { pressed: true, .. }
                | Event::PointerButton { pressed: true, .. }
                | Event::MouseWheel { .. }
        )
    }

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
