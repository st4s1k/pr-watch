use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptOwed {
    pub what: String,
    pub ticket: String,
    pub since: i64,
    pub resumed: bool,
    pub late: bool,
}
