use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::toolfeed::{Feed, Presses, Said, TypedPresses};
pub use prw_answers::instructions::{
    Instruction, InstructionAdd, InstructionEdit, InstructionPlace as Place,
    InstructionWords as Words, Instructions, LearnedFile, MineSkill as Mine,
};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Switch {
    #[serde(deserialize_with = "null_default")]
    pub which: String,
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
    #[serde(deserialize_with = "null_default")]
    pub how: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ClaudeAnswer {
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<Switch>,
    #[serde(deserialize_with = "null_default")]
    pub rules: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub instructions: Instructions,
}

impl ClaudeAnswer {
    pub fn switch(&self, which: &str) -> Option<&Switch> {
        self.switches.iter().find(|switch| switch.which == which)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HowPart {
    pub label: String,
    pub gist: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct How {
    pub name: String,
    pub about: String,
    pub steps: Vec<HowPart>,
    pub throughout: Vec<HowPart>,
    pub edited: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Editor {
    pub id: Option<i64>,
    pub kind: String,
    pub place: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LearnedEditor {
    pub scope: String,
    pub text: String,
}

pub const FIRST_HOW: &str = "prw-pr-review";

#[derive(Default)]
pub struct ClaudeState {
    pub feed: Feed<ClaudeAnswer>,
    pub presses: Presses,
    pub instruction_presses: TypedPresses<Instructions>,
    pub editor: Option<Editor>,
    pub learned_editor: Option<LearnedEditor>,
    pub how: Option<(String, Feed<How>)>,
    pub done: Option<String>,
    pub removing: Option<i64>,
    pub removing_learned: Option<String>,
}

const ADDRESS: &str = "/api/settings/ai-provider";

impl ClaudeState {
    pub fn instruction_said(&self, key: &str) -> Option<&Said> {
        self.instruction_presses.said(key)
    }

    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read(ADDRESS.into()));
    }

    pub fn switch(&mut self, which: &str, on: bool, prw: &dyn Prw) {
        let body = json!({"which": which, "on": on});
        self.done = None;
        self.presses.send(&format!("switch {which}"), || {
            prw.tool_post("/api/settings/ai-provider/switch".into(), body)
        });
    }

    pub fn show_how(&mut self, name: &str, prw: &dyn Prw) {
        if self.how.as_ref().is_some_and(|(kept, _)| kept == name) {
            return;
        }
        let mut feed = Feed::default();
        let path = format!("/api/settings/ai-provider/how?name={name}");
        feed.reread(|| prw.tool_read(path));
        self.how = Some((name.to_string(), feed));
    }

    pub fn reveal(&mut self, name: &str, prw: &dyn Prw) {
        let body = json!({"name": name, "file": "SKILL.md"});
        self.presses.send("reveal", || {
            prw.tool_post("/api/settings/ai-provider/reveal".into(), body)
        });
    }

    pub fn add_rules(&mut self, prw: &dyn Prw) {
        self.presses.send("rules", || {
            prw.tool_post("/api/settings/ai-provider/rules".into(), json!({}))
        });
    }

    pub fn save_instruction(&mut self, editor: &Editor, prw: &dyn Prw) {
        self.instruction_presses
            .send("instruction", || match editor.id {
                Some(id) => prw.edit_instruction(InstructionEdit {
                    id,
                    place: editor.place.clone(),
                    value: editor.value.clone(),
                }),
                None => prw.add_instruction(InstructionAdd {
                    kind: editor.kind.clone(),
                    place: editor.place.clone(),
                    value: editor.value.clone(),
                    step: None,
                    mode: None,
                }),
            });
    }

    pub fn remove_instruction(&mut self, id: i64, prw: &dyn Prw) {
        self.instruction_presses
            .send("instruction", || prw.remove_instruction(id));
    }

    pub fn pick_mine(&mut self, skill: &str, prw: &dyn Prw) {
        self.instruction_presses
            .send("mine", || prw.pick_mine_instruction(skill.to_string()));
    }

    pub fn save_learned(&mut self, scope: &str, text: &str, prw: &dyn Prw) {
        self.instruction_presses.send("learned", || {
            prw.edit_learned_instruction(scope.to_string(), text.to_string())
        });
    }

    pub fn remove_learned(&mut self, scope: &str, prw: &dyn Prw) {
        self.instruction_presses.send("learned", || {
            prw.remove_learned_instruction(scope.to_string())
        });
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        self.feed.poll(|| prw.tool_read(ADDRESS.into()));
        if let Some((_, feed)) = &mut self.how {
            feed.poll(|| prw.tool_read(String::new()));
        }
        for (key, told) in self.presses.poll() {
            self.pressed(&key, &told, prw);
        }
        for (key, result) in self.instruction_presses.poll_with(|_| String::new()) {
            if let Ok(listed) = result {
                if key == "instruction" {
                    self.editor = None;
                }
                if key == "learned" {
                    self.learned_editor = None;
                }
                self.removing = None;
                self.removing_learned = None;
                if let Some(answer) = self.feed.answer.as_mut() {
                    Arc::make_mut(answer).instructions = listed;
                }
            }
        }
    }

    fn pressed(&mut self, key: &str, told: &Told, prw: &dyn Prw) {
        if key.starts_with("switch ") {
            if told.ok {
                self.done = Some(told.message()).filter(|words| !words.is_empty());
            }
            match told.read::<ClaudeAnswer>("view") {
                Ok(view) => self.feed.answer = Some(Arc::new(view)),
                Err(_) => self.feed.reread(|| prw.tool_read(ADDRESS.into())),
            }
        }
    }
}
