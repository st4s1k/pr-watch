use std::collections::BTreeMap;

use prw_types::model::Model;
use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    #[serde(rename = "provider_rules")]
    ProviderRules,
    Groups,
    Tool,
    #[serde(rename = "")]
    Empty,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldPart {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: FieldKind,
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub default: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub live: bool,
    #[serde(deserialize_with = "NullDefault::read")]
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldSetting {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub help: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub more: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub advanced: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub fold: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub group: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub parts: Vec<FieldPart>,
}

impl FieldSetting {
    pub fn label_beside<'a>(&self, part: &'a FieldPart) -> Option<&'a str> {
        (self.parts.len() > 1 && !part.label.is_empty()).then_some(part.label.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelList {
    #[serde(deserialize_with = "NullDefault::read")]
    pub models: Vec<Model>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldModels {
    pub claude: ModelList,
    pub agy: ModelList,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fields {
    #[serde(deserialize_with = "NullDefault::read")]
    pub stamp: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sections: BTreeMap<String, Vec<FieldSetting>>,
    pub models: FieldModels,
}

impl Fields {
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

    pub fn part_mut(&mut self, key: &str) -> Option<&mut FieldPart> {
        self.sections
            .values_mut()
            .flatten()
            .flat_map(|setting| &mut setting.parts)
            .find(|part| part.key == key)
    }
}
