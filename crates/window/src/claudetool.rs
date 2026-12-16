use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::toolfeed::{Feed, Presses};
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
pub struct Place {
    pub v: String,
    pub l: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Words {
    #[serde(deserialize_with = "null_default")]
    pub place: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub shown: String,
    #[serde(deserialize_with = "null_default")]
    pub places: Vec<Place>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Instruction {
    #[serde(deserialize_with = "null_default")]
    pub id: i64,
    #[serde(rename = "where", deserialize_with = "null_default")]
    pub place: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub gone: String,
    #[serde(deserialize_with = "null_default")]
    pub watched: bool,
    #[serde(deserialize_with = "null_default")]
    pub words: Words,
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Mine {
    #[serde(deserialize_with = "null_default")]
    pub skill: String,
    #[serde(deserialize_with = "null_default")]
    pub gone: String,
    #[serde(deserialize_with = "null_default")]
    pub said: String,
    #[serde(deserialize_with = "null_default")]
    pub choices: Vec<[String; 2]>,
}

impl Mine {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LearnedFile {
    #[serde(deserialize_with = "null_default")]
    pub scope: String,
    #[serde(deserialize_with = "null_default")]
    pub place: String,
    #[serde(deserialize_with = "null_default")]
    pub watched: bool,
    #[serde(deserialize_with = "null_default")]
    pub steps: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Instructions {
    #[serde(deserialize_with = "null_default")]
    pub items: Vec<Instruction>,
    #[serde(deserialize_with = "null_default")]
    pub learned: Vec<LearnedFile>,
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub skills: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub mine: Mine,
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
    pub editor: Option<Editor>,
    pub learned_editor: Option<LearnedEditor>,
    pub how: Option<(String, Feed<How>)>,
    pub done: Option<String>,
    pub removing: Option<i64>,
    pub removing_learned: Option<String>,
}

const ADDRESS: &str = "/api/settings/ai-provider";

impl ClaudeState {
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
        let (path, body) = match editor.id {
            Some(id) => (
                "/api/tickets/instructions/edit",
                json!({"id": id, "where": editor.place, "value": editor.value}),
            ),
            None => (
                "/api/tickets/instructions/add",
                json!({"kind": editor.kind, "where": editor.place, "value": editor.value}),
            ),
        };
        self.presses
            .send("instruction", || prw.tool_post(path.into(), body));
    }

    pub fn remove_instruction(&mut self, id: i64, prw: &dyn Prw) {
        self.presses.send("instruction", || {
            prw.tool_post("/api/tickets/instructions/remove".into(), json!({"id": id}))
        });
    }

    pub fn pick_mine(&mut self, skill: &str, prw: &dyn Prw) {
        let body = json!({"skill": skill});
        self.presses.send("mine", || {
            prw.tool_post("/api/tickets/instructions/mine".into(), body)
        });
    }

    pub fn save_learned(&mut self, scope: &str, text: &str, prw: &dyn Prw) {
        let body = json!({"scope": scope, "text": text});
        self.presses.send("learned", || {
            prw.tool_post("/api/tickets/instructions/learned/edit".into(), body)
        });
    }

    pub fn remove_learned(&mut self, scope: &str, prw: &dyn Prw) {
        let body = json!({"scope": scope});
        self.presses.send("learned", || {
            prw.tool_post("/api/tickets/instructions/learned/remove".into(), body)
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
        } else if key == "instruction" || key == "mine" || key == "learned" {
            if told.ok {
                if key == "instruction" {
                    self.editor = None;
                }
                if key == "learned" {
                    self.learned_editor = None;
                }
                self.removing = None;
                self.removing_learned = None;
            }
            if let (Ok(listed), Some(answer)) =
                (told.read::<Instructions>(""), self.feed.answer.as_mut())
            {
                Arc::make_mut(answer).instructions = listed;
            }
        }
    }
}
