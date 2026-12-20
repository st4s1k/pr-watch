use serde_json::Value;

use crate::rules::storyfacts::StoryFacts;

pub(crate) struct Plan {
    pub facts: StoryFacts,
    pub named: Vec<String>,
    pub drawn: Option<Vec<Value>>,
    pub whys: Vec<String>,
    pub qa_empty: bool,
}
