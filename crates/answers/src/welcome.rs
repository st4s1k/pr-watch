use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Welcome {
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<MissingRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MissingRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub button: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub after: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub token: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub token_page: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub choices: Vec<Choice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}
