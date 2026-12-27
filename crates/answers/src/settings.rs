use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenRepo {
    pub repo: String,
    pub private: bool,
    pub watched: bool,
    pub folder: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeenReposAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<SeenRepo>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeysAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub keys: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingSaved {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stamp: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingRefused {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub errors: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigSave {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<String>,
    pub config: Value,
    pub check: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigSaveOutcome {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub errors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConfigAnswer {
    pub broken: Option<String>,
    pub config: Option<Value>,
    pub defaults: Value,
    #[serde(deserialize_with = "NullDefault::read")]
    pub errors: BTreeMap<String, Value>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub home: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub path: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub permission_rules: Vec<String>,
    pub rules: Value,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stamp: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state_dir: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UndoPreview {
    #[serde(deserialize_with = "NullDefault::read")]
    pub changes: Vec<Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetsAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub presets: Vec<Value>,
    pub error: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RefsAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelsSnapshot {
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub slots: BTreeMap<String, Option<Value>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoPickResult {
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli_name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub updated: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: String,
    pub snapshot: ModelsSnapshot,
}
