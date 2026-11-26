use crate::myprs::null_default;
use crate::prw::Told;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cost {
    #[serde(deserialize_with = "null_default")]
    pub reviews: String,
    pub mb: Option<u32>,
    pub of: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Raise {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
    #[serde(deserialize_with = "null_default")]
    pub queue: String,
    #[serde(deserialize_with = "null_default")]
    pub n: u32,
    #[serde(deserialize_with = "null_default")]
    pub yes: String,
    #[serde(deserialize_with = "null_default")]
    pub costs: Vec<Cost>,
    #[serde(deserialize_with = "null_default")]
    pub least: u32,
    #[serde(deserialize_with = "null_default")]
    pub always: bool,
    #[serde(deserialize_with = "null_default")]
    pub past: u32,
}

impl Raise {
    pub fn of(told: &Told) -> Option<Raise> {
        serde_json::from_value(told.body["ask"].clone())
            .ok()
            .filter(|ask: &Raise| !ask.queue.is_empty())
    }
}
