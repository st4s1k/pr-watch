// Settings › Claude Code, and the pick of Start in my session in Tickets, as the window keeps them: `GET /api/settings/claude`
// gives the three switches (each one `prw install` flag), the rule Permission rules adds and your instructions; a switch, a
// "How it works" panel, Open SKILL.md, Add them for me, an instruction's save or removal and the skill pick each press through
// `prw`, and every answer carries the list as it stands after it. The words (a place, a kind, an instruction's line, the choices
// of the pick) are `prw`'s.
use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::toolfeed::{Feed, Presses};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

/// One switch of Claude Code: `which` names it for `prw`, `status` is the line under it, `how` the skills it has a
/// "How it works" for.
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

/// A place an instruction may apply to: `v` is what is sent, `l` the words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Place {
    pub v: String,
    pub l: String,
}

/// An instruction in the words Settings lists it with.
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

/// One of your instructions: a file, a skill or a text, for every repo or one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Instruction {
    #[serde(deserialize_with = "null_default")]
    pub id: i64,
    #[serde(rename = "where", deserialize_with = "null_default")]
    pub place: String,
    /// `file`, `skill` or `text`.
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    /// The file, the skill, or the name of the text's file.
    #[serde(deserialize_with = "null_default")]
    pub value: String,
    /// A text's words.
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    /// Why it cannot be used now, or "".
    #[serde(deserialize_with = "null_default")]
    pub gone: String,
    #[serde(deserialize_with = "null_default")]
    pub watched: bool,
    #[serde(deserialize_with = "null_default")]
    pub words: Words,
}

impl Instruction {
    /// What the editor holds for it: a text's words, else its value.
    pub fn editable(&self) -> &str {
        if self.kind == "text" {
            &self.text
        } else {
            &self.value
        }
    }
}

/// The skill of Start in my session: the pick, its choices and why it is refused or gone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Mine {
    #[serde(deserialize_with = "null_default")]
    pub skill: String,
    #[serde(deserialize_with = "null_default")]
    pub gone: String,
    #[serde(deserialize_with = "null_default")]
    pub said: String,
    /// [value, words].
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

/// Your instructions as `GET /api/tickets/instructions` lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Instructions {
    #[serde(deserialize_with = "null_default")]
    pub items: Vec<Instruction>,
    #[serde(deserialize_with = "null_default")]
    pub repos: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub skills: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub mine: Mine,
}

/// `GET /api/settings/claude`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ClaudeAnswer {
    #[serde(deserialize_with = "null_default")]
    pub switches: Vec<Switch>,
    /// The rules Add them for me puts in `permissions.allow`.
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

/// One step, or one rule that applies throughout, of a skill.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HowPart {
    pub label: String,
    pub gist: String,
    pub text: String,
}

/// A skill's "How it works": its steps and what applies throughout, as `prw` cut its SKILL.md.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct How {
    pub name: String,
    pub about: String,
    pub steps: Vec<HowPart>,
    pub throughout: Vec<HowPart>,
    pub edited: bool,
}

/// The editor of one instruction, open in the row's place (`id` set) or at the end of the list (a new one).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Editor {
    pub id: Option<i64>,
    pub kind: String,
    pub place: String,
    pub value: String,
}

/// The skill whose "How it works" opens first.
pub const FIRST_HOW: &str = "prw-pr-review";

/// What the window keeps of Claude Code.
#[derive(Default)]
pub struct ClaudeState {
    pub feed: Feed<ClaudeAnswer>,
    pub presses: Presses,
    /// The editor open on an instruction, while one is.
    pub editor: Option<Editor>,
    /// The skill whose "How it works" shows, and what `prw` read of it.
    pub how: Option<(String, Feed<How>)>,
    /// What the last press that acted said ("Review skills: linked …").
    pub done: Option<String>,
    /// An instruction asked to be removed, until the question is answered.
    pub removing: Option<i64>,
}

const ADDRESS: &str = "/api/settings/claude";

impl ClaudeState {
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read(ADDRESS.into()));
    }

    pub fn is_busy(&self) -> bool {
        self.feed.is_busy()
            || self.presses.is_busy()
            || self.how.as_ref().is_some_and(|(_, feed)| feed.is_busy())
    }

    /// A switch pressed: on does what its `prw install` flag does, off undoes it.
    pub fn switch(&mut self, which: &str, on: bool, prw: &dyn Prw) {
        let body = json!({"which": which, "on": on});
        self.done = None;
        self.presses.send(&format!("switch {which}"), || {
            prw.tool_post("/api/settings/claude/switch".into(), body)
        });
    }

    /// "How it works" of `name`: read once as it opens, again when another skill is picked.
    pub fn show_how(&mut self, name: &str, prw: &dyn Prw) {
        if self.how.as_ref().is_some_and(|(kept, _)| kept == name) {
            return;
        }
        let mut feed = Feed::default();
        let path = format!("/api/settings/claude/how?name={name}");
        feed.reread(|| prw.tool_read(path));
        self.how = Some((name.to_string(), feed));
    }

    /// Open SKILL.md: the file of the skill shown in Finder.
    pub fn reveal(&mut self, name: &str, prw: &dyn Prw) {
        let body = json!({"name": name, "file": "SKILL.md"});
        self.presses.send("reveal", || {
            prw.tool_post("/api/settings/claude/reveal".into(), body)
        });
    }

    /// Add them for me: the permission rules into Claude Code's settings.
    pub fn add_rules(&mut self, prw: &dyn Prw) {
        self.presses.send("rules", || {
            prw.tool_post("/api/settings/claude/rules".into(), json!({}))
        });
    }

    /// The editor saved: a new instruction (`id` none) or the one of `id`.
    pub fn save_instruction(&mut self, editor: Editor, prw: &dyn Prw) {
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

    /// The skill Start in my session opens: kept at once, "" for none.
    pub fn pick_mine(&mut self, skill: &str, prw: &dyn Prw) {
        let body = json!({"skill": skill});
        self.presses.send("mine", || {
            prw.tool_post("/api/tickets/instructions/mine".into(), body)
        });
    }

    /// Takes the answers that came. An instruction saved closes its editor; a refused one keeps it and says why.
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
        } else if key == "instruction" || key == "mine" {
            if told.ok {
                if key == "instruction" {
                    self.editor = None;
                }
                self.removing = None;
            }
            if let (Ok(listed), Some(answer)) =
                (told.read::<Instructions>(""), self.feed.answer.as_mut())
            {
                Arc::make_mut(answer).instructions = listed;
            }
        }
    }
}
