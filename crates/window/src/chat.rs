use crate::chatlinks::{ChatLinks, ChatLinksUi};
use crate::chatmodel::ChatModel;
use crate::chattext::{Block, ChatText};
use crate::picturedialog::PictureDialog;
use crate::sessions::Watch;
use eframe::egui::ImageSource;
pub use prw_answers::chat::{
    Activity, Attached, ChatMessage, ChatRecord, CommandTrace, Fields, FileTrace, Marks, Source,
    ThreadAnswer,
};

pub trait AttachedUi {
    fn is_text(&self) -> bool;
    fn uri(&self) -> Option<String>;
    fn thumb(&self) -> Option<ImageSource<'static>>;
}

impl AttachedUi for Attached {
    fn is_text(&self) -> bool {
        std::path::Path::new(&self.path)
            .extension()
            .is_some_and(|e| e == "txt")
    }

    fn uri(&self) -> Option<String> {
        PictureDialog::draws(&self.path).then(|| {
            prw_types::hostpath::HostPath::to_file_uri(prw_types::System::current(), &self.path)
        })
    }

    fn thumb(&self) -> Option<ImageSource<'static>> {
        self.uri().map(|uri| ImageSource::Uri(uri.into()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub n: i64,
    pub at: String,
    pub who: String,
    pub kind: String,
    pub text: String,
    pub fields: Fields,
    pub run: bool,
    pub settled: bool,
    pub buttons: Vec<String>,
    pub blocks: Vec<Block>,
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

impl From<ChatMessage> for Message {
    fn from(message: ChatMessage) -> Self {
        let blocks = ChatText::blocks(&message.text);
        let time = prw_types::clock::parse(&message.at)
            .map_or_else(String::new, prw_types::clock::local_time);
        Self {
            n: message.n,
            at: message.at,
            who: message.who,
            kind: message.kind,
            text: message.text,
            fields: message.fields,
            run: message.run,
            settled: message.settled,
            buttons: message.buttons,
            blocks,
            time,
        }
    }
}

impl Message {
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thread {
    pub chat: ChatRecord,
    pub messages: Vec<Message>,
    pub busy: bool,
    pub working: String,
    pub now_since: String,
    pub activity: Option<Activity>,
    pub no_answer: bool,
    pub seen: Option<i64>,
    pub terminal: Option<Watch>,
    pub links: ChatLinks,
    pub marks: Marks,
    pub session: String,
    pub model: ChatModel,
}

impl From<ThreadAnswer> for Thread {
    fn from(answer: ThreadAnswer) -> Self {
        let links = answer.links;
        let mut messages: Vec<Message> = answer.messages.into_iter().map(Message::from).collect();
        for message in &mut messages {
            links.blocks(&mut message.blocks);
        }
        Self {
            chat: answer.chat,
            messages,
            busy: answer.busy,
            working: answer.working,
            now_since: answer.now_since,
            activity: answer.activity,
            no_answer: answer.no_answer,
            seen: answer.seen,
            terminal: answer.terminal,
            links,
            marks: answer.marks,
            session: answer.session,
            model: answer.model,
        }
    }
}

impl Thread {
    pub fn parse(body: &serde_json::Value) -> Result<Thread, serde_json::Error> {
        ThreadAnswer::parse_value(body).map(Self::from)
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
