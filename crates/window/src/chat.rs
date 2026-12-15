use crate::chatlinks::ChatLinks;
use crate::chatmodel::ChatModel;
use crate::chatround::RoundCard;
use crate::chattext::{Block, ChatText};
use crate::myprs::null_default;
use crate::picturedialog::PictureDialog;
use crate::sessions::Watch;
use eframe::egui::ImageSource;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ChatRecord {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub spec: String,
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    #[serde(deserialize_with = "null_default")]
    pub hold: String,
    #[serde(deserialize_with = "null_default")]
    pub borrowed: bool,
    #[serde(deserialize_with = "null_default")]
    pub buttons: BTreeMap<String, Vec<String>>,
}

impl ChatRecord {
    pub fn is_ended(&self) -> bool {
        self.state == "ended"
    }

    pub fn off(&self) -> &'static str {
        if self.hold == "moving" {
            "Its session starts in the new repo"
        } else {
            ""
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Source {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Attached {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub path: String,
}

impl Attached {
    pub fn is_text(&self) -> bool {
        std::path::Path::new(&self.path)
            .extension()
            .is_some_and(|e| e == "txt")
    }

    pub fn uri(&self) -> Option<String> {
        PictureDialog::draws(&self.path).then(|| format!("file://{}", self.path))
    }

    pub fn thumb(&self) -> Option<ImageSource<'static>> {
        self.uri().map(|uri| ImageSource::Uri(uri.into()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CommandTrace {
    #[serde(deserialize_with = "null_default")]
    pub command: String,
    #[serde(deserialize_with = "null_default")]
    pub failed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FileTrace {
    #[serde(deserialize_with = "null_default")]
    pub path: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub edited: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    #[serde(deserialize_with = "null_default")]
    pub started_at: String,
    #[serde(deserialize_with = "null_default")]
    pub duration_secs: i64,
    #[serde(deserialize_with = "null_default")]
    pub thinking: String,
    #[serde(deserialize_with = "null_default")]
    pub commands: Vec<CommandTrace>,
    #[serde(deserialize_with = "null_default")]
    pub files: Vec<FileTrace>,
}

impl Activity {
    pub fn compact_duration(secs: i64) -> String {
        let secs = secs.max(0);
        let (minutes, hours) = (secs / 60, secs / 3600);
        if hours > 0 {
            format!("{hours}h {:02}m", minutes % 60)
        } else if minutes > 0 {
            format!("{minutes}m {:02}s", secs % 60)
        } else {
            format!("{secs}s")
        }
    }

    pub fn live_secs(&self, now: i64) -> i64 {
        prw_types::clock::parse(&self.started_at)
            .map_or(self.duration_secs, |began| {
                (now - began).max(self.duration_secs)
            })
            .max(0)
    }

    pub fn failed_commands(&self) -> usize {
        self.commands.iter().filter(|cmd| cmd.failed).count()
    }

    pub fn summary(&self, secs: i64) -> String {
        let mut parts = Vec::new();
        if secs > 0 {
            parts.push(format!("Thought {}", Self::compact_duration(secs)));
        }
        if !self.commands.is_empty() {
            let n = self.commands.len();
            let word = if n == 1 { "command" } else { "commands" };
            parts.push(format!("{n} {word}"));
        }
        if !self.files.is_empty() {
            let n = self.files.len();
            let word = if n == 1 { "file" } else { "files" };
            parts.push(format!("{n} {word}"));
        }
        if parts.is_empty() && !self.thinking.is_empty() {
            return "Thought".into();
        }
        parts.join(" \u{b7} ")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Fields {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sources: Vec<Source>,
    #[serde(deserialize_with = "null_default")]
    pub attachments: Vec<Attached>,
    pub old: Option<String>,
    pub new: Option<String>,
    pub undo: Option<serde_json::Value>,
    #[serde(deserialize_with = "null_default")]
    pub undone: bool,
    #[serde(deserialize_with = "null_default")]
    pub action: String,
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub build: String,
    #[serde(deserialize_with = "null_default")]
    pub version: i64,
    #[serde(rename = "surfaceId", deserialize_with = "null_default")]
    pub surface_id: String,
    #[serde(deserialize_with = "null_default")]
    pub messages: Vec<serde_json::Value>,
    #[serde(deserialize_with = "null_default")]
    pub acted: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub closed: bool,
    pub round: Option<RoundCard>,
    pub activity: Option<Activity>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Message {
    pub n: i64,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    #[serde(deserialize_with = "null_default")]
    pub who: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub fields: Fields,
    #[serde(deserialize_with = "null_default")]
    pub run: bool,
    #[serde(deserialize_with = "null_default")]
    pub settled: bool,
    #[serde(deserialize_with = "null_default")]
    pub buttons: Vec<String>,
    #[serde(skip)]
    pub blocks: Vec<Block>,
    #[serde(skip)]
    pub time: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Says,
    Asks,
    Status,
    Changed,
    Working,
    Compacted,
    Card,
    Surface,
}

impl Form {
    const ALL: [(&'static str, Form); 10] = [
        ("say", Form::Says),
        ("action", Form::Says),
        ("surface", Form::Surface),
        ("ask", Form::Asks),
        ("status", Form::Status),
        ("changed", Form::Changed),
        ("switched", Form::Changed),
        ("edited", Form::Changed),
        ("working", Form::Working),
        ("compacted", Form::Compacted),
    ];
}

impl Message {
    fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Self>, D::Error> {
        let mut messages: Vec<Self> = null_default(from)?;
        for message in &mut messages {
            message.blocks = ChatText::blocks(&message.text);
            message.time = prw_types::clock::parse(&message.at)
                .map_or_else(String::new, prw_types::clock::local_time);
        }
        Ok(messages)
    }

    pub fn form(&self) -> Form {
        Form::ALL
            .iter()
            .find(|(word, _)| *word == self.kind)
            .map_or(Form::Card, |(_, form)| *form)
    }

    pub fn is_yours(&self) -> bool {
        self.who == "you"
    }

    pub fn is_the_sessions(&self) -> bool {
        self.who == "session"
    }

    pub fn is_chips(&self) -> bool {
        self.kind == "surface" && self.fields.surface_id == "chips"
    }

    pub fn can_undo(&self) -> bool {
        self.fields
            .undo
            .as_ref()
            .is_some_and(|token| !token.is_null())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Thread {
    pub chat: ChatRecord,
    #[serde(deserialize_with = "Message::read")]
    pub messages: Vec<Message>,
    #[serde(deserialize_with = "null_default")]
    pub busy: bool,
    #[serde(deserialize_with = "null_default")]
    pub working: String,
    #[serde(deserialize_with = "null_default")]
    pub now_since: String,
    pub activity: Option<Activity>,
    #[serde(deserialize_with = "null_default")]
    pub no_answer: bool,
    pub seen: Option<i64>,
    pub terminal: Option<Watch>,
    #[serde(deserialize_with = "null_default")]
    pub links: ChatLinks,
    #[serde(flatten)]
    pub marks: Marks,
    #[serde(deserialize_with = "null_default")]
    pub session: String,
    #[serde(deserialize_with = "null_default")]
    pub model: ChatModel,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Marks {
    #[serde(deserialize_with = "null_default")]
    pub waits: bool,
    #[serde(deserialize_with = "null_default")]
    pub unread: bool,
}

impl Thread {
    pub fn parse(body: &serde_json::Value) -> Result<Thread, serde_json::Error> {
        let mut thread = Thread::deserialize(body)?;
        for message in &mut thread.messages {
            thread.links.blocks(&mut message.blocks);
        }
        Ok(thread)
    }

    pub fn is_empty_draft(message: &Message) -> bool {
        message.kind == "draft" && message.fields.version == 0
    }

    pub fn last(&self) -> i64 {
        self.messages.last().map_or(0, |message| message.n)
    }

    pub fn has_draft(&self) -> bool {
        self.messages.iter().any(|message| message.kind == "draft")
    }

    pub fn pictures(&self) -> impl Iterator<Item = String> + '_ {
        self.messages
            .iter()
            .flat_map(|message| &message.fields.attachments)
            .filter_map(Attached::uri)
    }
}
