use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionPlace {
    pub v: String,
    pub l: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstructionWords {
    #[serde(deserialize_with = "NullDefault::read")]
    pub place: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub shown: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub places: Vec<InstructionPlace>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Instruction {
    #[serde(deserialize_with = "NullDefault::read")]
    pub id: i64,
    #[serde(rename = "where", deserialize_with = "NullDefault::read")]
    pub place: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub value: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub step: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mode: String,
    #[serde(
        deserialize_with = "NullDefault::read",
        skip_serializing_if = "String::is_empty"
    )]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub gone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub changed: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub watched: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub words: InstructionWords,
}

impl Instruction {
    pub fn editable(&self) -> &str {
        if self.kind == "text" {
            &self.text
        } else {
            &self.value
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MineSkill {
    #[serde(deserialize_with = "NullDefault::read")]
    pub skill: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub gone: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub said: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub choices: Vec<[String; 2]>,
}

impl MineSkill {
    pub fn words_of<'a>(&'a self, value: &'a str) -> &'a str {
        self.choices
            .iter()
            .find(|[kept, _]| kept == value)
            .map_or(value, |[_, words]| words.as_str())
    }

    pub fn all_words(&self) -> Vec<&str> {
        self.choices
            .iter()
            .map(|[_, words]| words.as_str())
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearnedFile {
    #[serde(deserialize_with = "NullDefault::read")]
    pub scope: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub place: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub watched: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub steps: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Instructions {
    #[serde(deserialize_with = "NullDefault::read")]
    pub items: Vec<Instruction>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub learned: Vec<LearnedFile>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub skills: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mine: MineSkill,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items_unread: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub learned_unread: Option<String>,
}

impl Instructions {
    pub fn keep_unread_rows(&mut self, shown: &Instructions) {
        if self.items_unread.is_some() {
            self.items.clone_from(&shown.items);
        }
        if self.learned_unread.is_some() {
            self.learned.clone_from(&shown.learned);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstructionAdd {
    pub kind: String,
    pub place: String,
    pub value: String,
    pub step: Option<String>,
    pub mode: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstructionEdit {
    pub id: i64,
    pub place: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstructionOutcome {
    pub message: String,
    pub instructions: Instructions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstructionRefusal {
    pub refusal: crate::refusal::Refusal,
    pub instructions: Box<Instructions>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstructionReply {
    pub ok: bool,
    pub message: String,
    pub instructions: Instructions,
}

impl InstructionReply {
    pub fn from_outcome(outcome: InstructionOutcome) -> Self {
        Self {
            ok: true,
            message: outcome.message,
            instructions: outcome.instructions,
        }
    }

    pub fn from_refusal(err: InstructionRefusal) -> Self {
        Self {
            ok: false,
            message: err.refusal.words,
            instructions: *err.instructions,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketDraftFile {
    #[serde(deserialize_with = "NullDefault::read")]
    pub name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}
