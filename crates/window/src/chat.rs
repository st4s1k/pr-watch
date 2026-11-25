// The chat dock's data: the wire types of `GET /api/chat` (a chat's record and its whole thread) as `prw` words them. `prw`
// works out what the window would otherwise compare: for each message whether it follows the same sender's closely (`run`),
// whether its card's wait is over (`settled`) and the buttons it still shows, and the working line's words. The window draws
// them and keeps what you have seen.
use crate::chattext::{Block, ChatText};
use crate::myprs::null_default;
use crate::sessions::Watch;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// The spec of the chat that drafts a Jira ticket, as `prw` names it.
pub const NEW_TICKET: &str = "New ticket";
/// The spec of a ticket's own chat.
pub const TICKET: &str = "Ticket";

/// A chat's record: which use it is, where its session stands and the cards its use draws.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ChatRecord {
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub spec: String,
    /// `started`, `stopped` (no session now; the next message starts one) or `ended`.
    #[serde(deserialize_with = "null_default")]
    pub state: String,
    /// Why the box is off: `moving` while the ticket's session starts in a new repo.
    #[serde(deserialize_with = "null_default")]
    pub hold: String,
    /// Its session is another card's: no End chat session and no Stop.
    #[serde(deserialize_with = "null_default")]
    pub borrowed: bool,
    #[serde(deserialize_with = "null_default")]
    pub buttons: BTreeMap<String, Vec<String>>,
}

impl ChatRecord {
    pub fn is_ended(&self) -> bool {
        self.state == "ended"
    }

    /// The words the box shows while it is off, empty while it is on.
    pub fn off(&self) -> &'static str {
        if self.hold == "moving" {
            "Its session starts in the new repo"
        } else {
            ""
        }
    }
}

/// A place a session read in: its label, and the link when it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Source {
    #[serde(deserialize_with = "null_default")]
    pub label: String,
    #[serde(deserialize_with = "null_default")]
    pub link: String,
}

/// A file or text sent along with a message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Attached {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub path: String,
}

impl Attached {
    /// A text, as `prw` kept it, is a `.txt` file.
    pub fn is_text(&self) -> bool {
        self.path.ends_with(".txt")
    }
}

/// What a message carries besides its words.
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
    /// A changed line: what it was and what it is now.
    pub old: Option<String>,
    pub new: Option<String>,
    /// A token that lets Undo take the change back, and whether it was taken.
    pub undo: Option<serde_json::Value>,
    #[serde(deserialize_with = "null_default")]
    pub undone: bool,
    /// A line of the app that has a button: `send-again` or `start-and-send`.
    #[serde(deserialize_with = "null_default")]
    pub action: String,
    /// What a card of the Ticket chat acts on: the ticket, the ask for a ticket, the story to build.
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub build: String,
}

/// One message of the thread.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Message {
    pub n: i64,
    #[serde(deserialize_with = "null_default")]
    pub at: String,
    /// `you`, `session` or `app`.
    #[serde(deserialize_with = "null_default")]
    pub who: String,
    #[serde(deserialize_with = "null_default")]
    pub kind: String,
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub fields: Fields,
    /// It follows the same sender's message closely.
    #[serde(deserialize_with = "null_default")]
    pub run: bool,
    /// Its card's wait is over.
    #[serde(deserialize_with = "null_default")]
    pub settled: bool,
    /// The buttons its card shows while it waits.
    #[serde(deserialize_with = "null_default")]
    pub buttons: Vec<String>,
    #[serde(skip)]
    pub blocks: Vec<Block>,
    #[serde(skip)]
    pub time: String,
}

/// How a message is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// The words of you or the session, in a bubble.
    Says,
    /// An ask of the session: a bubble with an amber edge.
    Asks,
    /// A line of the app, centred, some with a button.
    Status,
    /// A change the session made, with its Undo.
    Changed,
    /// The session's own working words: drawn by the working line.
    Working,
    /// A card of the chat's use: its label, title, text and buttons.
    Card,
}

impl Form {
    /// The words `prw` gives a message's kind, each with the form it is drawn in; any other kind is a card.
    const ALL: [(&'static str, Form); 5] = [
        ("say", Form::Says),
        ("ask", Form::Asks),
        ("status", Form::Status),
        ("changed", Form::Changed),
        ("working", Form::Working),
    ];
}

impl Message {
    fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Self>, D::Error> {
        let mut messages: Vec<Self> = null_default(from)?;
        for message in &mut messages {
            message.blocks = ChatText::blocks(&message.text);
            message.time = prw_core::clock::parse(&message.at)
                .map_or_else(String::new, prw_core::clock::local_time);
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

    pub fn can_undo(&self) -> bool {
        self.fields
            .undo
            .as_ref()
            .is_some_and(|token| !token.is_null())
    }
}

/// The whole `GET /api/chat` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Thread {
    pub chat: ChatRecord,
    #[serde(deserialize_with = "Message::read")]
    pub messages: Vec<Message>,
    /// The session is working.
    #[serde(deserialize_with = "null_default")]
    pub busy: bool,
    /// What the working line says, worded by `prw`.
    #[serde(deserialize_with = "null_default")]
    pub working: String,
    /// When the session began what it does now.
    #[serde(deserialize_with = "null_default")]
    pub now_since: String,
    /// The session did not answer in 10 minutes.
    #[serde(deserialize_with = "null_default")]
    pub no_answer: bool,
    /// The number of the last message you have seen, as the chat's folder keeps it.
    pub seen: Option<i64>,
    /// The session that runs, for Open terminal; none when no session runs.
    pub terminal: Option<Watch>,
}

impl Thread {
    pub fn parse(body: &serde_json::Value) -> Result<Thread, serde_json::Error> {
        Thread::deserialize(body)
    }

    /// The number of the last message, 0 for none.
    pub fn last(&self) -> i64 {
        self.messages.last().map_or(0, |message| message.n)
    }

    pub fn has_draft(&self) -> bool {
        self.messages.iter().any(|message| message.kind == "draft")
    }
}
