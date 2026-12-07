use crate::myprs::null_default;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HistoryAnswer {
    #[serde(deserialize_with = "null_default")]
    pub searched: bool,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub sprints: Vec<HistorySprint>,
}

impl HistoryAnswer {
    pub fn parse(body: &str) -> Result<HistoryAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HistorySprint {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub active: bool,
    #[serde(deserialize_with = "null_default")]
    pub when: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub stories: Vec<HistoryStory>,
    #[serde(deserialize_with = "null_default")]
    pub tickets: Vec<HistoryTicket>,
    #[serde(deserialize_with = "null_default")]
    pub prs: Vec<HistoryPr>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HistoryStory {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
    #[serde(deserialize_with = "null_default")]
    pub tickets: Vec<HistoryTicket>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HistoryTicket {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub prs: Vec<HistoryPr>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HistoryPr {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    #[serde(deserialize_with = "null_default")]
    pub day: String,
    #[serde(rename = "where", deserialize_with = "null_default")]
    pub place: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
}
