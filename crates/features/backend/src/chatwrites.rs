use std::sync::Arc;

use prw_answers::chat::ChatPressOutcome;
use prw_answers::refusal::Refusal;
use prw_chat::apityped::PlainApi;
use prw_chat::chips::Chips;
use prw_newticket::api::NewTicketApi;
use prw_store::chat::Chat;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_store::DbChange;
use prw_tickets::CommentSeen;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::Value;

pub(crate) struct OpenedTriage {
    pub chat_id: String,
    pub key: String,
    pub comment_id: String,
    pub n: i64,
    pub prompt: String,
}

pub(crate) struct ChatOpened {
    pub args: Value,
    pub registry: Arc<Registry>,
    pub state_dir: StateDir,
}

impl DbChange for ChatOpened {
    type Answer = (
        Result<ChatPressOutcome, Refusal>,
        Option<String>,
        Option<OpenedTriage>,
    );

    fn apply(self, db: &mut Db) -> Self::Answer {
        let now = clock::now();
        let opened = PlainApi::open_typed(db, &self.args, now);
        let chat = opened
            .as_ref()
            .ok()
            .and_then(|out| out.chat_id.as_deref())
            .and_then(|id| Chat::get(db, id));
        let triage = chat
            .as_ref()
            .and_then(|chat| Some((&chat.id, chat.ticket()?)))
            .and_then(|(id, key)| {
                CommentSeen {
                    reg: &self.registry,
                    key,
                    now,
                }
                .into_chat(db, &self.state_dir, id)
                .map(|triaged| {
                    let prompt = triaged.triage.prompt();
                    OpenedTriage {
                        chat_id: id.clone(),
                        key: triaged.triage.key,
                        comment_id: triaged.triage.comment_id,
                        n: triaged.n,
                        prompt,
                    }
                })
            });
        let need_chips = if triage.is_some() {
            None
        } else {
            chat.as_ref()
                .filter(|chat| Chips::claim(db, chat))
                .map(|chat| chat.id.clone())
        };
        (opened, need_chips, triage)
    }
}

pub(crate) struct ChipsClaimed {
    pub id: String,
}

impl DbChange for ChipsClaimed {
    type Answer = Option<String>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        Chat::get(db, &self.id)
            .filter(|chat| Chips::claim(db, chat))
            .map(|chat| chat.id)
    }
}

pub(crate) struct ChipsKept {
    pub id: String,
    pub lines: Vec<String>,
}

impl DbChange for ChipsKept {
    type Answer = bool;

    fn apply(self, db: &mut Db) -> bool {
        Chips::keep(db, &self.id, &self.lines, clock::now())
    }
}

pub(crate) enum ChatPlain {
    WidgetClose { id: String, n: i64 },
    Seen { id: String, n: i64 },
}

pub(crate) struct ChatTypedWrite(pub ChatPlain);

impl DbChange for ChatTypedWrite {
    type Answer = Result<ChatPressOutcome, Refusal>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        let now = clock::now();
        match self.0 {
            ChatPlain::WidgetClose { id, n } => PlainApi::widget_close_typed(db, &id, n, now),
            ChatPlain::Seen { id, n } => PlainApi::seen_typed(db, &id, n),
        }
    }
}

pub(crate) enum Plain {
    Unlink,
    Title,
    Discard,
    Dismiss,
}

pub(crate) struct ChatWrite {
    pub plain: Plain,
    pub body: Value,
}

impl DbChange for ChatWrite {
    type Answer = (u16, Value);

    fn apply(self, db: &mut Db) -> Self::Answer {
        let (body, now) = (&self.body, clock::now());
        match self.plain {
            Plain::Unlink => NewTicketApi::unlink(db, body),
            Plain::Title => NewTicketApi::title(db, body, now),
            Plain::Discard => NewTicketApi::discard(db, body, now),
            Plain::Dismiss => NewTicketApi::dismiss(db, body),
        }
    }
}
