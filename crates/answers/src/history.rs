use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub searched: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sprints: Vec<HistorySprint>,
}

impl HistoryAnswer {
    pub fn parse(body: &str) -> Result<HistoryAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistorySprint {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub active: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub when: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stories: Vec<HistoryStory>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tickets: Vec<HistoryTicket>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: Vec<HistoryPr>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryStory {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tickets: Vec<HistoryTicket>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryTicket {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: Vec<HistoryPr>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryPr {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub day: String,
    #[serde(rename = "where", deserialize_with = "NullDefault::read")]
    pub place: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
}
