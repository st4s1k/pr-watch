// The UI kit model: part kinds, the five required states (or reasons why a part lacks one), live setting fixtures,
// the `Part` trait every toolkit part implements, and `Catalog` with validation and reverse usage links.
use crate::theme;
use egui::Ui;
use std::collections::BTreeMap;
use std::fmt;

/// The index groups of the UI kit pane
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PartKind {
    Button,
    Row,
    Card,
    Bar,
    Dialog,
    Menu,
    Fold,
    Other,
}

impl PartKind {
    pub const ALL: [PartKind; 8] = [
        PartKind::Button,
        PartKind::Row,
        PartKind::Card,
        PartKind::Bar,
        PartKind::Dialog,
        PartKind::Menu,
        PartKind::Fold,
        PartKind::Other,
    ];

    /// Plural group heading in the left index
    pub fn title(self) -> &'static str {
        match self {
            PartKind::Button => "Buttons",
            PartKind::Row => "Rows",
            PartKind::Card => "Cards",
            PartKind::Bar => "Bars",
            PartKind::Dialog => "Dialogs",
            PartKind::Menu => "Menus",
            PartKind::Fold => "Folds",
            PartKind::Other => "Other",
        }
    }

    /// Singular kind name shown under "What it is"
    pub fn label(self) -> &'static str {
        match self {
            PartKind::Button => "Button",
            PartKind::Row => "Row",
            PartKind::Card => "Card",
            PartKind::Bar => "Bar",
            PartKind::Dialog => "Dialog",
            PartKind::Menu => "Menu",
            PartKind::Fold => "Fold",
            PartKind::Other => "Other",
        }
    }
}

/// The five states every toolkit part accounts for
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PartState {
    Normal,
    Hover,
    Disabled,
    Busy,
    Error,
}

impl PartState {
    pub const ALL: [PartState; 5] = [
        PartState::Normal,
        PartState::Hover,
        PartState::Disabled,
        PartState::Busy,
        PartState::Error,
    ];

    pub fn title(self) -> &'static str {
        match self {
            PartState::Normal => "Normal",
            PartState::Hover => "Hover",
            PartState::Disabled => "Disabled",
            PartState::Busy => "Busy",
            PartState::Error => "Error",
        }
    }
}

/// Whether a part draws a state or explains why it cannot have one ("None. <why>")
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StateEntry {
    Shown,
    Lacks(&'static str),
}

/// All five states of a part
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PartStates {
    pub normal: StateEntry,
    pub hover: StateEntry,
    pub disabled: StateEntry,
    pub busy: StateEntry,
    pub error: StateEntry,
}

impl PartStates {
    pub fn get(self, state: PartState) -> StateEntry {
        match state {
            PartState::Normal => self.normal,
            PartState::Hover => self.hover,
            PartState::Disabled => self.disabled,
            PartState::Busy => self.busy,
            PartState::Error => self.error,
        }
    }

    pub fn entries(self) -> [(PartState, StateEntry); 5] {
        [
            (PartState::Normal, self.normal),
            (PartState::Hover, self.hover),
            (PartState::Disabled, self.disabled),
            (PartState::Busy, self.busy),
            (PartState::Error, self.error),
        ]
    }

    pub fn has_any_shown(self) -> bool {
        self.entries()
            .into_iter()
            .any(|(_, entry)| entry == StateEntry::Shown)
    }
}

/// A live setting's value, edited beside each shown state
#[derive(Clone, PartialEq, Debug)]
pub enum SettingValue {
    Text(String),
    Bool(bool),
    Number(f32),
    Choice {
        selected: usize,
        options: &'static [&'static str],
    },
}

impl SettingValue {
    pub fn type_name(&self) -> &'static str {
        match self {
            SettingValue::Text(_) => "text",
            SettingValue::Bool(_) => "bool",
            SettingValue::Number(_) => "number",
            SettingValue::Choice { .. } => "choice",
        }
    }

    pub fn display_value(&self) -> String {
        match self {
            SettingValue::Text(s) => format!("\"{s}\""),
            SettingValue::Bool(b) => b.to_string(),
            SettingValue::Number(n) => format!("{n}"),
            SettingValue::Choice { selected, options } => {
                options.get(*selected).copied().unwrap_or("").to_string()
            }
        }
    }
}

/// One documented setting of a part: its name, type/default, and plain-language meaning
#[derive(Clone, PartialEq, Debug)]
pub struct Setting {
    pub name: &'static str,
    pub default: SettingValue,
    pub meaning: &'static str,
}

impl Setting {
    pub fn text(name: &'static str, default: &str, meaning: &'static str) -> Self {
        Setting {
            name,
            default: SettingValue::Text(default.to_string()),
            meaning,
        }
    }

    pub fn bool(name: &'static str, default: bool, meaning: &'static str) -> Self {
        Setting {
            name,
            default: SettingValue::Bool(default),
            meaning,
        }
    }

    pub fn number(name: &'static str, default: f32, meaning: &'static str) -> Self {
        Setting {
            name,
            default: SettingValue::Number(default),
            meaning,
        }
    }

    pub fn choice(
        name: &'static str,
        selected: usize,
        options: &'static [&'static str],
        meaning: &'static str,
    ) -> Self {
        Setting {
            name,
            default: SettingValue::Choice { selected, options },
            meaning,
        }
    }
}

/// Live setting values held in memory for one drawn state copy
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Fixture {
    values: BTreeMap<&'static str, SettingValue>,
}

impl Fixture {
    pub fn from_settings(settings: &[Setting]) -> Self {
        let mut values = BTreeMap::new();
        for s in settings {
            values.insert(s.name, s.default.clone());
        }
        Fixture { values }
    }

    pub fn get(&self, name: &str) -> Option<&SettingValue> {
        self.values.get(name)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut SettingValue> {
        self.values.get_mut(name)
    }

    pub fn set(&mut self, name: &'static str, value: SettingValue) {
        self.values.insert(name, value);
    }

    pub fn text(&self, name: &str) -> &str {
        match self.values.get(name) {
            Some(SettingValue::Text(s)) => s.as_str(),
            _ => "",
        }
    }

    pub fn bool(&self, name: &str) -> bool {
        match self.values.get(name) {
            Some(SettingValue::Bool(b)) => *b,
            _ => false,
        }
    }

    pub fn set_bool(&mut self, name: &'static str, on: bool) {
        if let Some(SettingValue::Bool(b)) = self.values.get_mut(name) {
            *b = on;
        }
    }

    pub fn number(&self, name: &str) -> f32 {
        match self.values.get(name) {
            Some(SettingValue::Number(n)) => *n,
            _ => 0.0,
        }
    }

    pub fn choice(&self, name: &str) -> &str {
        match self.values.get(name) {
            Some(SettingValue::Choice { selected, options }) => {
                options.get(*selected).copied().unwrap_or("")
            }
            _ => "",
        }
    }

    pub fn set_choice(&mut self, name: &'static str, picked: &str) {
        if let Some(SettingValue::Choice { selected, options }) = self.values.get_mut(name) {
            if let Some(index) = options.iter().position(|o| *o == picked) {
                *selected = index;
            }
        }
    }
}

/// Every shared visual part of `prw-ui` describes itself and draws its states through this trait
pub trait Part {
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    fn kind(&self) -> PartKind;
    fn note(&self) -> &'static str;
    fn made_of(&self) -> &'static [&'static str] {
        &[]
    }
    fn settings(&self) -> Vec<Setting> {
        Vec::new()
    }
    fn states(&self) -> PartStates;
    fn draw(&self, ui: &mut Ui, state: PartState, fixture: &mut Fixture);
}

/// Why `Catalog::try_register` refused a part
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CatalogError {
    DuplicateId(&'static str),
    NoShownStates(&'static str),
    InvalidLacksReason {
        id: &'static str,
        state: PartState,
        reason: &'static str,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::DuplicateId(id) => write!(f, "part `{id}` is already registered"),
            CatalogError::NoShownStates(id) => {
                write!(f, "part `{id}` has no shown states and cannot be listed")
            }
            CatalogError::InvalidLacksReason { id, state, reason } => write!(
                f,
                "part `{id}` state {state:?} lacks reason `{reason}` must start with \"None. \""
            ),
        }
    }
}

impl std::error::Error for CatalogError {}

/// The validated registry of UI kit parts
#[derive(Default)]
pub struct Catalog {
    parts: Vec<Box<dyn Part>>,
}

impl Catalog {
    pub fn new() -> Self {
        Catalog { parts: Vec::new() }
    }

    /// Every visual part shipped by `prw-ui`
    pub fn toolkit() -> Self {
        let mut catalog = Self::new();
        for part in crate::kitparts::all() {
            catalog
                .try_register(part)
                .expect("every built-in toolkit part is valid");
        }
        catalog
    }

    /// Registers `part` if its id is unique, it shows at least one state, and every `Lacks` reason starts with `"None. "`
    pub fn try_register(&mut self, part: Box<dyn Part>) -> Result<(), CatalogError> {
        let id = part.id();
        if self.parts.iter().any(|existing| existing.id() == id) {
            return Err(CatalogError::DuplicateId(id));
        }
        let states = part.states();
        if !states.has_any_shown() {
            return Err(CatalogError::NoShownStates(id));
        }
        for (state, entry) in states.entries() {
            if let StateEntry::Lacks(reason) = entry {
                if !reason.starts_with("None. ") || reason.len() <= "None. ".len() {
                    return Err(CatalogError::InvalidLacksReason { id, state, reason });
                }
            }
        }
        self.parts.push(part);
        Ok(())
    }

    pub fn parts(&self) -> &[Box<dyn Part>] {
        &self.parts
    }

    pub fn by_id(&self, id: &str) -> Option<&dyn Part> {
        self.parts
            .iter()
            .find(|part| part.id() == id)
            .map(Box::as_ref)
    }

    pub fn by_kind(&self, kind: PartKind) -> Vec<&dyn Part> {
        self.parts
            .iter()
            .filter(|part| part.kind() == kind)
            .map(Box::as_ref)
            .collect()
    }

    /// Every part whose `made_of()` names `id`
    pub fn used_in(&self, id: &str) -> Vec<&dyn Part> {
        self.parts
            .iter()
            .filter(|part| part.made_of().contains(&id))
            .map(Box::as_ref)
            .collect()
    }

    /// Draws one state of `part`, isolating its egui id and applying forced hover or disabled styling
    pub fn draw_state(part: &dyn Part, ui: &mut Ui, state: PartState, fixture: &mut Fixture) {
        ui.push_id((part.id(), state), |ui| match state {
            PartState::Hover => theme::with_forced_hover(ui, |ui| part.draw(ui, state, fixture)),
            PartState::Disabled => {
                ui.scope(|ui| {
                    ui.disable();
                    part.draw(ui, state, fixture);
                });
            }
            PartState::Normal | PartState::Busy | PartState::Error => {
                part.draw(ui, state, fixture);
            }
        });
    }
}
