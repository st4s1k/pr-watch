use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub key: String,
    pub url: String,
    pub title: String,
    pub assignee: String,
    pub status: String,
    pub mine: bool,
    pub over: bool,
    pub by_hand: bool,
}
