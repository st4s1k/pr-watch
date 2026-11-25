// The plain settings of Settings' other sections: the wire types of `GET /api/settings/fields` (each section's settings, each
// with its parts, their value, default and choices) and the state that reads them. `prw` says what each setting is, what it
// shows now and what it may be; the window draws them and works out nothing. A save goes through `SettingsState`, as
// GitHub's and Jira's do.
use crate::myprs::null_default;
use crate::prw::Prw;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// How a part is drawn and what it saves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    /// On or off.
    Switch,
    /// Free text, saved when focus leaves it.
    Text,
    /// A whole number, typed like text.
    Number,
    /// A time of day, `HH:MM`, typed like text.
    Clock,
    /// One of the choices, in a list.
    Pick,
    /// An interval in seconds: a list of presets.
    Time,
    /// The watched repos, one row each.
    Repos,
    /// The rules of how PRs are reviewed.
    Rules,
    /// Named lists of GitHub logins.
    Groups,
    /// Lines of text, one entry each, saved when focus leaves it.
    Lines,
    /// A tool with a screen of its own, drawn by its key.
    Tool,
    #[default]
    #[serde(other)]
    Other,
}

impl FieldKind {
    /// Whether the part is typed in (saved on Enter or when focus leaves it) and not chosen.
    pub fn is_typed(self) -> bool {
        matches!(self, FieldKind::Text | FieldKind::Number | FieldKind::Clock)
    }

    /// Whether the part is a tool drawn by its key and kept through `prw` by presses of its own, and not saved as a key.
    pub fn is_tool(self) -> bool {
        matches!(
            self,
            FieldKind::Repos
                | FieldKind::Rules
                | FieldKind::Groups
                | FieldKind::Lines
                | FieldKind::Tool
        )
    }
}

/// One key of a setting.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FieldPart {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    /// What stands before it with others, or its unit "(min)" after it alone.
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: FieldKind,
    /// What Settings shows: what is saved, or for a switch and a list its default.
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    /// The hint of an empty text.
    #[serde(deserialize_with = "null_default")]
    pub default: String,
    /// False while the switch it hangs on is off: it is greyed.
    #[serde(deserialize_with = "null_default")]
    pub live: bool,
    /// [value, words] of a list.
    #[serde(deserialize_with = "null_default")]
    pub choices: Vec<[String; 2]>,
}

impl FieldPart {
    /// The words of a value in the choices, or the value itself.
    pub fn words<'a>(&'a self, value: &'a str) -> &'a str {
        self.choices
            .iter()
            .find(|[kept, _]| kept == value)
            .map_or(value, |[_, words]| words.as_str())
    }

    /// Its unit when it has one: "(min)" shows after the field.
    pub fn unit(&self) -> Option<&str> {
        self.label.starts_with('(').then_some(self.label.as_str())
    }
}

/// One setting: a name, its help and its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FieldSetting {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub help: String,
    /// Under the section's Advanced fold.
    #[serde(deserialize_with = "null_default")]
    pub advanced: bool,
    /// A heading over this setting and the ones after it, until the next one.
    #[serde(deserialize_with = "null_default")]
    pub group: String,
    #[serde(deserialize_with = "null_default")]
    pub parts: Vec<FieldPart>,
}

/// The whole `GET /api/settings/fields` answer: the settings of each section, by the section's key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Fields {
    #[serde(deserialize_with = "null_default")]
    pub sections: BTreeMap<String, Vec<FieldSetting>>,
}

impl Fields {
    pub fn parse(body: &str) -> Result<Fields, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// The settings of the section `key`.
    pub fn section(&self, key: &str) -> &[FieldSetting] {
        self.sections.get(key).map_or(&[], Vec::as_slice)
    }

    /// The part that keeps `key`, in any section.
    pub fn part(&self, key: &str) -> Option<&FieldPart> {
        self.sections
            .values()
            .flatten()
            .flat_map(|setting| &setting.parts)
            .find(|part| part.key == key)
    }

    fn part_mut(&mut self, key: &str) -> Option<&mut FieldPart> {
        self.sections
            .values_mut()
            .flatten()
            .flat_map(|setting| &mut setting.parts)
            .find(|part| part.key == key)
    }
}

type Reading = Receiver<Result<Fields, String>>;

/// What the window keeps of these settings: the last answer, why a read failed and the read in flight.
#[derive(Default)]
pub struct FieldsState {
    pub answer: Option<Arc<Fields>>,
    pub failed: Option<String>,
    /// The Search settings text the answer is for: only the settings it keeps are in the answer.
    pub find: String,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in.
    again: bool,
}

impl FieldsState {
    /// Reads, unless a read is in flight; then it reads once that one is in.
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.fields_found(self.find.clone()));
        }
    }

    /// Reads with this Search text.
    pub fn read_found(&mut self, find: String, prw: &dyn Prw) {
        self.find = find;
        self.read(prw);
    }

    /// What `key` holds in the last answer.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.answer
            .as_ref()?
            .part(key)
            .map(|part| part.value.as_str())
    }

    /// Whether `key` is a part the user picks and does not type (a switch, a list).
    pub fn is_chosen(&self, key: &str) -> bool {
        self.answer
            .as_ref()
            .and_then(|fields| fields.part(key))
            .is_some_and(|part| !part.kind.is_typed())
    }

    /// Shows `key` as `value` until the next read: a save landed.
    pub fn patch(&mut self, key: &str, value: &str) {
        if let Some(part) = self
            .answer
            .as_mut()
            .and_then(|fields| Arc::make_mut(fields).part_mut(key))
        {
            part.value = value.to_string();
        }
    }

    /// Takes the answer that came; a failed read keeps the last answer.
    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Reading settings ended without an answer".into()))
                }
            };
            if let Some(result) = result {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.failed = None;
                        self.answer = Some(Arc::new(answer));
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.reading.is_none() && std::mem::take(&mut self.again) {
            self.reading = Some(prw.fields_found(self.find.clone()));
        }
    }
}
