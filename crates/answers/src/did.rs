use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidPart {
    #[serde(deserialize_with = "NullDefault::read")]
    pub t: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub code: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidRow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub what: Vec<DidPart>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub why: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub book: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    Done,
    Working,
    Skipped,
    #[default]
    #[serde(other)]
    Waiting,
}

impl StepState {
    pub fn of(word: &str) -> StepState {
        match word {
            "done" => StepState::Done,
            "working" => StepState::Working,
            "skipped" => StepState::Skipped,
            _ => StepState::Waiting,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidStep {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub state: StepState,
    #[serde(deserialize_with = "NullDefault::read")]
    pub says: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub rows: Vec<DidRow>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub empty: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidResult {
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidPanel {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub running: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub head: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub summary: Vec<String>,
    pub result: Option<DidResult>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: Vec<DidStep>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub first: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub none: String,
}

impl DidPanel {
    pub fn parse(body: &str) -> Result<DidPanel, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidPanelWire {
    #[serde(deserialize_with = "NullDefault::read")]
    pub panel: DidPanel,
}

impl DidPanelWire {
    pub fn parse(body: &str) -> Result<DidPanelWire, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidRun {
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub label: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub tone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub findings: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DidPicker {
    #[serde(deserialize_with = "NullDefault::read")]
    pub runs: Vec<DidRun>,
    pub pick: Option<String>,
}

impl DidPicker {
    pub fn parse(body: &str) -> Result<DidPicker, serde_json::Error> {
        serde_json::from_str(body)
    }
}
