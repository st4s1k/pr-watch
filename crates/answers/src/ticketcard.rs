use std::collections::BTreeMap;

use prw_types::StateVersion;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mineparts::Watch;
use crate::myprs::PlanCriterion;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionChip {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli_name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub cli_why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub continued_from: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketCard {
    #[serde(deserialize_with = "NullDefault::read")]
    pub say: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub owner: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub href: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub criteria: Vec<PlanCriterion>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub empty: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: CardPrs,
    pub term: Option<Watch>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sessions: Vec<SessionChip>,
    #[serde(rename = "bothProviders", deserialize_with = "NullDefault::read")]
    pub both_providers: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub questions: Vec<CardQuestion>,
    pub dialog: Option<CardDialog>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPrs {
    #[serde(deserialize_with = "NullDefault::read")]
    pub full: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub chat_key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    pub answer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(deserialize_with = "StateVersion::deserialize_opt")]
    pub version: Option<StateVersion>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub drafts: Vec<DraftRef>,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub round: Vec<RoundQuestion>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl CardQuestion {
    pub fn chat_key(&self) -> &str {
        if self.chat_key.is_empty() {
            &self.key
        } else {
            &self.chat_key
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftRef {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoundQuestion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<usize>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub recommended: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardDialog {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub n: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub of: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub choices: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub multi: bool,
}
