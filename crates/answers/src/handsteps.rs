use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandStep {
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ticked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandSteps {
    #[serde(deserialize_with = "NullDefault::read")]
    pub word: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub done: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tickable: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<HandStep>,
}
