use crate::myprs::null_default;
use crate::prw::Prw;
use prw_core::cli::models::Models;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Switch,
    Text,
    Number,
    Clock,
    Pick,
    Time,
    Repos,
    Rules,
    Groups,
    Tool,
    #[default]
    #[serde(other)]
    Other,
}

impl FieldKind {
    pub fn is_typed(self) -> bool {
        matches!(self, FieldKind::Text | FieldKind::Number | FieldKind::Clock)
    }

    pub fn is_tool(self) -> bool {
        matches!(
            self,
            FieldKind::Repos | FieldKind::Rules | FieldKind::Groups | FieldKind::Tool
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FieldPart {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: FieldKind,
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub default: String,
    #[serde(deserialize_with = "null_default")]
    pub live: bool,
    #[serde(deserialize_with = "null_default")]
    pub choices: Vec<[String; 2]>,
}

impl FieldPart {
    pub fn words<'a>(&'a self, value: &'a str) -> &'a str {
        self.choices
            .iter()
            .find(|[kept, _]| kept == value)
            .map_or(value, |[_, words]| words.as_str())
    }

    pub fn unit(&self) -> Option<&str> {
        self.label.starts_with('(').then_some(self.label.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FieldSetting {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub help: String,
    #[serde(deserialize_with = "null_default")]
    pub advanced: bool,
    #[serde(deserialize_with = "null_default")]
    pub group: String,
    #[serde(deserialize_with = "null_default")]
    pub parts: Vec<FieldPart>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FieldModels {
    pub claude: Models,
    pub agy: Models,
}

impl Default for FieldModels {
    fn default() -> Self {
        Self {
            claude: Models::claude(),
            agy: Models::agy_defaults(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Fields {
    #[serde(deserialize_with = "null_default")]
    pub sections: BTreeMap<String, Vec<FieldSetting>>,
    pub models: FieldModels,
}

impl Fields {
    pub fn parse(body: &str) -> Result<Fields, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn section(&self, key: &str) -> &[FieldSetting] {
        self.sections.get(key).map_or(&[], Vec::as_slice)
    }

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

#[derive(Default)]
pub struct FieldsState {
    pub answer: Option<Arc<Fields>>,
    pub failed: Option<String>,
    pub find: String,
    reading: Option<Reading>,
    again: bool,
}

impl FieldsState {
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(prw.fields_found(self.find.clone()));
        }
    }

    pub fn read_found(&mut self, find: String, prw: &dyn Prw) {
        self.find = find;
        self.read(prw);
    }

    pub fn value(&self, key: &str) -> Option<&str> {
        self.answer
            .as_ref()?
            .part(key)
            .map(|part| part.value.as_str())
    }

    pub fn is_chosen(&self, key: &str) -> bool {
        self.answer
            .as_ref()
            .and_then(|fields| fields.part(key))
            .is_some_and(|part| !part.kind.is_typed())
    }

    pub fn patch(&mut self, key: &str, value: &str) {
        if let Some(part) = self
            .answer
            .as_mut()
            .and_then(|fields| Arc::make_mut(fields).part_mut(key))
        {
            part.value = value.to_string();
        }
    }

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
