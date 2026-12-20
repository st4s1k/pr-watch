use serde::{Deserialize, Serialize};

use crate::myprs::FoldPress;
use crate::reviews::Held;
use crate::wire::NullDefault;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueTone {
    Blue,
    Amber,
    #[default]
    #[serde(other)]
    Muted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueMark {
    #[default]
    Place,
    Running,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueOpens {
    Reviews,
    Mine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueWorkers {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tip: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub n: u32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub less: Step,
    #[serde(deserialize_with = "NullDefault::read")]
    pub more: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
}

impl Way {
    pub fn word(self) -> &'static str {
        match self {
            Way::Up => "up",
            Way::Down => "down",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moves {
    #[serde(deserialize_with = "NullDefault::read")]
    pub up: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub down: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueBar {
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: QueueTone,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repo: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mine: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub stub: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mark: QueueMark,
    #[serde(deserialize_with = "NullDefault::read")]
    pub place: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: QueueTone,
    #[serde(deserialize_with = "NullDefault::read")]
    pub next: Vec<String>,
    pub held: Option<Held>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub presses: Vec<FoldPress>,
    pub opens: Option<QueueOpens>,
    #[serde(rename = "move")]
    pub moves: Option<Moves>,
}

impl QueueRow {
    pub fn label(&self) -> String {
        let said = [self.title.as_str(), self.what.as_str(), self.why.as_str()];
        let said = said.into_iter().chain(self.next.iter().map(String::as_str));
        said.filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueList {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub workers: QueueWorkers,
    pub empty: Option<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub bar: QueueBar,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<QueueRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub queues: Vec<QueueList>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub notes: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub placed: bool,
}

impl QueueAnswer {
    pub fn parse(body: &str) -> Result<QueueAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cost {
    #[serde(deserialize_with = "NullDefault::read")]
    pub reviews: String,
    pub mb: Option<u32>,
    pub of: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Raise {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub queue: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub n: u32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub yes: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub costs: Vec<Cost>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub least: u32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub always: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub past: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueuePress {
    Order { key: String, way: Way },
    Reset,
    Workers { queue: String, n: u32, ack: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueOutcome {
    Done(String),
    Raise(Raise),
    Ask {
        title: String,
        sub: String,
        yes: String,
    },
}
