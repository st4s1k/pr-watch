use serde::{Deserialize, Serialize};

use crate::instructions::Instructions;
use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switch {
    #[serde(deserialize_with = "NullDefault::read")]
    pub which: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub status: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub how: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClaudeAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub switches: Vec<Switch>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rules: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub instructions: Instructions,
}

impl ClaudeAnswer {
    pub fn switch(&self, which: &str) -> Option<&Switch> {
        self.switches.iter().find(|switch| switch.which == which)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwitchOutcome {
    #[serde(deserialize_with = "NullDefault::read")]
    pub ok: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub view: ClaudeAnswer,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HowPart {
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub gist: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct How {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub about: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<HowPart>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub throughout: Vec<HowPart>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub edited: bool,
}
