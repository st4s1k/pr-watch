use crate::chat::{Attached, Fields, Message, Thread};
use crate::chatbox::ChatBox;
use crate::chatinput::{ChatInput, SlashCommand};
use crate::chatlook::ChatLook;
use crate::chatpane::ChatGo;
use crate::chatsurface::{ChatSurface, Pressed};
use crate::chattext::ChatText;
use crate::desk::Desk;
use crate::draftstate::DraftState;
use crate::fileopens::FileOpens;
use crate::picturedialog::PictureDialog;
use crate::prw::{Prw, ReadFileError};
use crate::reading::Reading;
use eframe::egui::Id;
use prw_answers::chat::{ChatPress, ChatPressOutcome, ChatSend, ThreadAnswer, WidgetAction};
use prw_answers::newticket::{AskPress, NeededHow, NeededOpened};
use prw_ui::surface::Held;
use prw_ui::tabs::TabMark;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

const READ_EVERY: f64 = 3.0;
const SENDING: &str = "Sending\u{2026}";
static NEXT_SERIAL: AtomicU64 = AtomicU64::new(1);

type PendingRead = (String, bool, Receiver<Result<Vec<u8>, ReadFileError>>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatUse {
    pub args: Value,
    pub title: String,
}

impl ChatUse {
    pub fn clean() -> ChatUse {
        ChatUse {
            args: json!({}),
            title: "Chat".into(),
        }
    }

    pub fn needed(ask: &str) -> ChatUse {
        ChatUse {
            args: json!({"needed": ask}),
            title: "New ticket".into(),
        }
    }

    pub fn ticket(key: &str) -> ChatUse {
        ChatUse {
            args: json!({"key": key}),
            title: format!("Chat \u{b7} {key}"),
        }
    }

    pub fn question(key: &str, id: &str) -> ChatUse {
        ChatUse {
            args: json!({"key": key, "question": id}),
            title: format!("Question \u{b7} {key}"),
        }
    }

    pub fn pr(key: &str, ticket: Option<&str>) -> ChatUse {
        let mut args = json!({"pr": key});
        if let Some(ticket) = ticket {
            args["key"] = json!(ticket);
        }
        ChatUse {
            args,
            title: format!("Chat \u{b7} {key}"),
        }
    }

    pub fn repo(name: &str) -> ChatUse {
        ChatUse {
            args: json!({"repo": name}),
            title: format!("Chat \u{b7} {name}"),
        }
    }

    pub fn is_card(&self) -> bool {
        self.args["key"].is_string() || self.args["pr"].is_string()
    }

    pub fn is_clean(&self) -> bool {
        self.args.as_object().is_none_or(serde_json::Map::is_empty)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChatAct {
    Stop,
    Model,
    Undo,
    Mark,
}

#[derive(Clone)]
enum Doing {
    Open,
    Send,
    Say,
    Act(ChatAct),
    Card,
    Needed(String),
    NeededDismissed,
    Seen { n: i64, before: i64 },
    Clear,
    Widget(i64),
    Close(i64),
}

struct Pressing {
    doing: Doing,
    answer: PressingAnswer,
}

enum PressingAnswer {
    Chat(Receiver<Result<ChatPressOutcome, String>>),
    Unit(Receiver<Result<String, String>>),
    Needed(Receiver<Result<Option<NeededOpened>, String>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    Needed(String),
    NeededDismissed,
    Seen,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ChatScroll {
    pub at_end: bool,
    pub down: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct PollFlags {
    again: bool,
    viewed: bool,
}

pub struct Sending {
    pub message: Message,
    held: ChatInput,
    stored: Option<i64>,
}

impl Sending {
    fn of(held: ChatInput) -> Sending {
        let text = held.text.trim().to_string();
        let attachments = held
            .rows
            .iter()
            .map(|row| Attached {
                name: row.title(),
                path: String::new(),
            })
            .collect();
        Sending {
            message: Message {
                who: "you".into(),
                kind: "say".into(),
                blocks: ChatText::blocks(&text),
                text,
                time: SENDING.into(),
                fields: Fields {
                    attachments,
                    ..Fields::default()
                },
                ..Message::default()
            },
            held,
            stored: None,
        }
    }

    fn say(text: &str) -> Sending {
        let text = text.trim().to_string();
        Sending {
            message: Message {
                who: "you".into(),
                kind: "say".into(),
                blocks: ChatText::blocks(&text),
                text,
                time: SENDING.into(),
                ..Message::default()
            },
            held: ChatInput::default(),
            stored: None,
        }
    }
}

pub struct ChatState {
    serial: u64,
    pub using: Option<ChatUse>,
    pub id: Option<String>,
    pub thread: Option<Arc<Thread>>,
    pub failed: Option<String>,
    pub note: String,
    pub input: ChatInput,
    pub sending: Option<Sending>,
    pub draft: DraftState,
    pub scroll: ChatScroll,
    pub away: bool,
    pub surfaces: BTreeMap<i64, ChatSurface>,
    pub closing: BTreeSet<i64>,
    pub open_traces: BTreeSet<i64>,
    pub live_trace_open: bool,
    pub picture: Option<PictureDialog>,
    pub focus: bool,
    picking: Option<Receiver<Vec<PathBuf>>>,
    reading_files: Vec<PendingRead>,
    reading: Option<Receiver<Result<ThreadAnswer, String>>>,
    flags: PollFlags,
    next: f64,
    pressing: Vec<Pressing>,
    files: FileOpens,
    told: i64,
    owed: Option<i64>,
    every: f64,
    since: Option<i64>,
    seen: Option<i64>,
    last: i64,
}

impl Default for ChatState {
    fn default() -> Self {
        ChatState {
            serial: NEXT_SERIAL.fetch_add(1, Ordering::Relaxed),
            using: None,
            id: None,
            thread: None,
            failed: None,
            note: String::new(),
            input: ChatInput::default(),
            sending: None,
            draft: DraftState::default(),
            scroll: ChatScroll {
                at_end: true,
                down: false,
            },
            away: false,
            surfaces: BTreeMap::new(),
            closing: BTreeSet::new(),
            open_traces: BTreeSet::new(),
            live_trace_open: false,
            picture: None,
            focus: false,
            picking: None,
            reading_files: Vec::new(),
            reading: None,
            flags: PollFlags::default(),
            next: 0.0,
            pressing: Vec::new(),
            files: FileOpens::default(),
            told: 0,
            owed: None,
            every: READ_EVERY,
            since: None,
            seen: None,
            last: 0,
        }
    }
}

impl ChatState {
    pub fn box_id(&self) -> Id {
        ChatBox::id(self.serial)
    }

    pub fn toggle_trace(&mut self, n: i64) {
        if !self.open_traces.remove(&n) {
            self.open_traces.insert(n);
        }
    }

    pub fn is_sending(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Send | Doing::Say))
    }

    pub fn is_acting(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Act(_)))
    }

    pub fn is_stopping(&self) -> bool {
        self.acts(ChatAct::Stop)
    }

    pub fn is_picking(&self) -> bool {
        self.acts(ChatAct::Model)
    }

    fn pick_model(&mut self, prw: &dyn Prw, model: &str, effort: &str) {
        if self.is_acting() {
            return;
        }
        if let Some(thread) = self.thread.as_mut() {
            Arc::make_mut(thread).model.take(model, effort);
        }
        let (model, effort) = (model.to_string(), effort.to_string());
        self.act(prw, ChatAct::Model, |id| ChatPress::Model {
            id,
            model,
            effort,
        });
    }

    fn acts(&self, kind: ChatAct) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Act(at) if at == kind))
    }

    pub fn record(&self) -> Option<&crate::chat::ChatRecord> {
        self.thread.as_ref().map(|thread| &thread.chat)
    }

    pub fn drafts(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| thread.has_draft())
    }

    pub fn title(&self) -> String {
        self.using
            .as_ref()
            .map_or_else(|| "Chat".to_string(), |using| using.title.clone())
    }

    pub fn opening(prw: &dyn Prw, using: ChatUse) -> ChatState {
        let answer = prw.chat_press(ChatPress::Open {
            args: using.args.clone(),
        });
        ChatState {
            using: Some(using),
            pressing: vec![Pressing {
                doing: Doing::Open,
                answer: PressingAnswer::Chat(answer),
            }],
            ..ChatState::default()
        }
    }

    pub fn is_opening(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Open))
    }

    pub fn is_clearing(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Clear))
    }

    pub fn clear(&mut self, prw: &dyn Prw) {
        if !self.is_clearing() {
            self.post(prw, Doing::Clear, |id| ChatPress::Clear { id });
        }
    }

    fn forget_thread(&mut self) {
        if let Some(thread) = self.thread.take() {
            self.input.gone.extend(thread.pictures());
        }
    }

    pub fn gone(&mut self) -> Vec<String> {
        std::mem::take(&mut self.input.gone)
    }

    fn drop_sending(&mut self) {
        if let Some(mut sending) = self.sending.take() {
            sending.held.clear();
            self.input.gone.extend(sending.held.gone);
        }
    }

    pub fn let_go(mut self) -> Vec<String> {
        self.drop_sending();
        self.input.clear();
        self.forget_thread();
        self.gone()
    }

    fn cleared(&mut self, prw: &dyn Prw, id: &str) {
        self.drop_sending();
        self.forget_thread();
        let using = ChatUse::clean();
        *self = ChatState {
            using: Some(using),
            id: Some(id.to_string()),
            input: std::mem::take(&mut self.input),
            pressing: std::mem::take(&mut self.pressing),
            ..ChatState::default()
        };
        self.read(prw);
    }

    pub fn mark(&self) -> TabMark {
        let Some(thread) = &self.thread else {
            return TabMark::None;
        };
        let waits = thread.marks.waits || self.draft.is_ready();
        TabMark::of(waits, thread.marks.unread, thread.busy, &thread.chat.state)
    }

    pub fn retry(&mut self, prw: &dyn Prw) {
        if self.id.is_none() {
            if !self.is_opening() {
                self.note.clear();
                let using = self.using.clone().unwrap_or_else(ChatUse::clean);
                let answer = prw.chat_press(ChatPress::Open {
                    args: using.args.clone(),
                });
                self.using = Some(using);
                self.pressing.push(Pressing {
                    doing: Doing::Open,
                    answer: PressingAnswer::Chat(answer),
                });
            }
            return;
        }
        self.failed = None;
        self.read(prw);
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        let Some(id) = &self.id else { return };
        if self.reading.is_some() {
            self.flags.again = true;
        } else {
            self.reading = Some(prw.chat_read(id.clone(), 0));
        }
    }

    fn post(&mut self, prw: &dyn Prw, doing: Doing, build: impl FnOnce(String) -> ChatPress) {
        let Some(id) = &self.id else { return };
        let answer = prw.chat_press(build(id.clone()));
        self.pressing.push(Pressing {
            doing,
            answer: PressingAnswer::Chat(answer),
        });
    }

    pub fn go(&mut self, prw: &dyn Prw, desk: &dyn Desk, go: Option<ChatGo>) -> Option<String> {
        match go {
            Some(ChatGo::Clear) => self.clear(prw),
            Some(ChatGo::Send) => self.send(prw),
            Some(ChatGo::Say(text)) => self.say(prw, &text),
            Some(ChatGo::Again) => self.start_again(prw),
            Some(ChatGo::Retry) => self.retry(prw),
            Some(ChatGo::Stop) => self.act(prw, ChatAct::Stop, |id| ChatPress::Stop { id }),
            Some(ChatGo::Undo(n)) => self.undo(prw, n),
            Some(ChatGo::Card(n, label)) => self.card(prw, n, &label),
            Some(ChatGo::Widget(n, id)) => return self.widget(prw, n, &id),
            Some(ChatGo::WidgetWrite(n, id, held)) => self.write_widget(n, &id, held),
            Some(ChatGo::CloseWidget(n)) => self.close_widget(prw, n),
            Some(ChatGo::Round(key, marks)) => {
                if !self.is_acting() {
                    let marks = marks.as_array().cloned().unwrap_or_default();
                    self.pressing.push(Pressing {
                        doing: Doing::Act(ChatAct::Mark),
                        answer: PressingAnswer::Unit(prw.ticket_mark(key, marks)),
                    });
                }
            }
            Some(ChatGo::Files) => self.pick(desk.pick_files()),
            Some(ChatGo::Model(model, effort)) => self.pick_model(prw, &model, &effort),
            Some(ChatGo::File(path)) => self.files.open(prw, path),
            _ => {}
        }
        None
    }

    pub fn send(&mut self, prw: &dyn Prw) {
        let off = self.record().is_some_and(|chat| !chat.off().is_empty());
        if self.id.is_none() || !self.input.ready(off, self.is_sending()) {
            return;
        }
        if let Some(command) = self.input.slash_command() {
            self.input.clear();
            match command {
                SlashCommand::Exit => self.act(prw, ChatAct::Stop, |id| ChatPress::Stop { id }),
                SlashCommand::Clear => self.clear(prw),
            }
            return;
        }
        let send = self.input.send_data();
        self.post(prw, Doing::Send, |id| ChatPress::Send { id, send });
        self.sending = Some(Sending::of(std::mem::take(&mut self.input)));
        self.scroll = ChatScroll {
            at_end: true,
            down: true,
        };
    }

    pub fn say(&mut self, prw: &dyn Prw, text: &str) {
        if self.id.is_none() || self.is_sending() {
            return;
        }
        let send = ChatSend {
            text: text.to_string(),
            ..ChatSend::default()
        };
        self.post(prw, Doing::Say, |id| ChatPress::Send { id, send });
        self.sending = Some(Sending::say(text));
        self.scroll = ChatScroll {
            at_end: true,
            down: true,
        };
    }

    pub fn start_again(&mut self, prw: &dyn Prw) {
        if !self.is_sending() {
            let send = ChatSend {
                start: true,
                ..ChatSend::default()
            };
            self.post(prw, Doing::Say, |id| ChatPress::Send { id, send });
        }
    }

    fn act(&mut self, prw: &dyn Prw, kind: ChatAct, build: impl FnOnce(String) -> ChatPress) {
        if !self.is_acting() {
            self.post(prw, Doing::Act(kind), build);
        }
    }

    pub fn undo(&mut self, prw: &dyn Prw, n: i64) {
        self.act(prw, ChatAct::Undo, |id| ChatPress::Undo { id, n });
    }

    pub fn card(&mut self, prw: &dyn Prw, n: i64, label: &str) {
        let Some(message) = self
            .thread
            .as_ref()
            .and_then(|thread| thread.messages.iter().find(|message| message.n == n))
            .cloned()
        else {
            return;
        };
        let key = if message.fields.key.is_empty() {
            self.using
                .as_ref()
                .and_then(|using| using.args["key"].as_str())
                .unwrap_or_default()
                .to_string()
        } else {
            message.fields.key.clone()
        };
        let build = if message.fields.build.is_empty() {
            &key
        } else {
            &message.fields.build
        };
        let (doing, answer) = match label {
            "Build it" => (
                Doing::Card,
                PressingAnswer::Unit(prw.ticket_build(build.clone())),
            ),
            "Not needed" => (
                Doing::NeededDismissed,
                PressingAnswer::Needed(prw.needed_press(AskPress::Dismiss {
                    id: message.fields.id.clone(),
                })),
            ),
            "Open a ticket\u{2026}" => (
                Doing::Needed(message.fields.id.clone()),
                PressingAnswer::Needed(prw.needed_press(AskPress::Open {
                    id: message.fields.id.clone(),
                    how: NeededHow::Open,
                })),
            ),
            "Chat about it" => (
                Doing::Needed(message.fields.id.clone()),
                PressingAnswer::Needed(prw.needed_press(AskPress::Open {
                    id: message.fields.id.clone(),
                    how: NeededHow::Chat,
                })),
            ),
            _ => return,
        };
        self.pressing.push(Pressing { doing, answer });
    }

    pub fn widget(&mut self, prw: &dyn Prw, n: i64, id: &str) -> Option<String> {
        let is_chips = self
            .thread
            .as_ref()
            .is_some_and(|thread| thread.messages.iter().any(|m| m.n == n && m.is_chips()));
        let pressed = self.surfaces.get_mut(&n)?.press(id)?;
        match pressed {
            Pressed::Open(url) => Some(url),
            Pressed::Event {
                name,
                source,
                label,
                context,
            } => {
                if is_chips {
                    if name == "say" {
                        if let Some(text) =
                            context["text"].as_str().filter(|t| !t.trim().is_empty())
                        {
                            self.say(prw, text);
                        }
                    }
                    return None;
                }
                if let Some(shown) = self.surfaces.get_mut(&n) {
                    shown.sending = Some(id.to_owned());
                }
                let action = WidgetAction {
                    n,
                    label,
                    key: id.to_string(),
                    name,
                    source_component_id: source,
                    context,
                };
                self.post(prw, Doing::Widget(n), |id| ChatPress::Widget { id, action });
                None
            }
        }
    }

    pub fn write_widget(&mut self, n: i64, id: &str, held: Held) {
        if let Some(shown) = self.surfaces.get_mut(&n) {
            shown.write(id, held);
        }
    }

    pub fn close_widget(&mut self, prw: &dyn Prw, n: i64) {
        if self.closing.insert(n) {
            self.post(prw, Doing::Close(n), |id| ChatPress::WidgetClose { id, n });
        }
    }

    pub fn see(&mut self, prw: &dyn Prw, n: i64) {
        if n <= self.told || self.id.is_none() {
            return;
        }
        let doing = Doing::Seen {
            n,
            before: self.told,
        };
        self.told = n;
        self.owed = None;
        self.post(prw, doing, |id| ChatPress::Seen { id, n });
    }

    pub fn scrolled(&mut self, at_end: bool) {
        self.scroll.at_end = at_end;
        if at_end {
            self.away = false;
            self.seen = Some(self.last);
        }
    }

    pub fn divider(&self) -> Option<i64> {
        let seen = match self.since {
            Some(since) if since >= 0 => Some(since),
            _ => self.seen,
        }
        .filter(|seen| *seen > 0)?;
        self.thread
            .as_ref()?
            .messages
            .iter()
            .find(|message| message.n > seen && !message.is_yours() && !message.is_chips())
            .map(|message| message.n)
    }

    fn loaded(&mut self, thread: Thread) {
        if let Some(before) = self.owed.take() {
            self.told = before;
        }
        let last = thread.last();
        if self.since.is_none() && thread.seen.is_some_and(|seen| seen < last) {
            self.since = thread.seen;
        }
        self.seen = match self.seen {
            None => Some(thread.seen.unwrap_or(last)),
            Some(_) if self.scroll.at_end && self.flags.viewed => Some(last),
            old => old,
        };
        if last > self.last {
            self.away = !self.scroll.at_end;
            self.last = last;
        }
        let mut surfaces = std::mem::take(&mut self.surfaces);
        self.surfaces = thread
            .messages
            .iter()
            .filter(|message| message.kind == "surface" && !message.fields.closed)
            .map(|message| {
                let mut shown = surfaces.remove(&message.n).unwrap_or_default();
                shown.take(&message.fields);
                (message.n, shown)
            })
            .collect();
        if self
            .sending
            .as_ref()
            .and_then(|sending| sending.stored)
            .is_some_and(|stored| last >= stored)
        {
            self.drop_sending();
        }
        if !thread.busy {
            self.live_trace_open = false;
        }
        self.thread = Some(Arc::new(thread));
    }

    pub fn pick(&mut self, answer: Receiver<Vec<PathBuf>>) {
        self.picking = Some(answer);
    }

    fn picked(&mut self) {
        let Some(receiver) = &self.picking else {
            return;
        };
        let Some(outcome) = Reading::<Vec<PathBuf>>::recv_raw(receiver) else {
            return;
        };
        let paths = outcome.unwrap_or_default();
        self.picking = None;
        for path in paths {
            self.input.queue_path(&path, false);
        }
    }

    fn drain_paths(&mut self, prw: &dyn Prw) {
        for (path, once) in std::mem::take(&mut self.input.pending_paths) {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(if once { "mockup.png" } else { "file" })
                .to_string();
            let rx = prw.read_file(path);
            self.reading_files.push((name, once, rx));
        }
        let mut waiting = Vec::new();
        for (name, once, rx) in std::mem::take(&mut self.reading_files) {
            match Reading::<Result<Vec<u8>, ReadFileError>>::recv_raw(&rx) {
                Some(Some(Ok(bytes))) => {
                    if once {
                        self.input.attach_file_once(&name, &bytes);
                    } else {
                        self.input.attach_file(&name, &bytes);
                    }
                }
                Some(Some(Err(why))) => {
                    if !once {
                        self.input.why = format!("{name} could not be read: {why}.");
                    }
                }
                None => waiting.push((name, once, rx)),
                Some(None) => {}
            }
        }
        self.reading_files = waiting;
    }

    pub fn poll(
        &mut self,
        prw: &dyn Prw,
        now: f64,
        look: ChatLook,
        draft_shown: bool,
    ) -> Option<ChatEvent> {
        self.picked();
        self.drain_paths(prw);
        let shown = look.every().is_some();
        self.every = look.every().unwrap_or(READ_EVERY);
        self.flags.viewed = look == ChatLook::Viewed;
        let mut event = None;
        if let Some(receiver) = &self.reading {
            if let Some(outcome) = Reading::<Result<ThreadAnswer, String>>::recv_raw(receiver) {
                let result = outcome
                    .unwrap_or_else(|| Err("Reading the chat ended without an answer".into()));
                self.reading = None;
                self.next = now + self.every;
                match result {
                    Ok(answer) => {
                        self.failed = None;
                        self.loaded(Thread::from(answer));
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        for pressing in std::mem::take(&mut self.pressing) {
            let doing = pressing.doing;
            match pressing.answer {
                PressingAnswer::Chat(rx) => {
                    match Reading::<Result<ChatPressOutcome, String>>::recv_raw(&rx) {
                        Some(outcome) => {
                            let result =
                                outcome.unwrap_or_else(|| Err("prw did not answer".into()));
                            event = self.answered(prw, doing, &result).or(event);
                        }
                        None => self.pressing.push(Pressing {
                            doing,
                            answer: PressingAnswer::Chat(rx),
                        }),
                    }
                }
                PressingAnswer::Unit(rx) => {
                    match Reading::<Result<String, String>>::recv_raw(&rx) {
                        Some(outcome) => {
                            let result = outcome
                                .unwrap_or_else(|| Err("prw did not answer".into()))
                                .map(|_| ());
                            event = self.answered_typed(prw, doing, result).or(event);
                        }
                        None => self.pressing.push(Pressing {
                            doing,
                            answer: PressingAnswer::Unit(rx),
                        }),
                    }
                }
                PressingAnswer::Needed(rx) => {
                    match Reading::<Result<Option<NeededOpened>, String>>::recv_raw(&rx) {
                        Some(outcome) => {
                            let result = outcome
                                .unwrap_or_else(|| Err("prw did not answer".into()))
                                .map(|_| ());
                            event = self.answered_typed(prw, doing, result).or(event);
                        }
                        None => self.pressing.push(Pressing {
                            doing,
                            answer: PressingAnswer::Needed(rx),
                        }),
                    }
                }
            }
        }
        if self.files.poll() {
            self.note = self.files.note().to_owned();
        }
        if self.id.is_some()
            && self.reading.is_none()
            && (self.flags.again || (shown && now >= self.next))
        {
            self.flags.again = false;
            self.read(prw);
        }
        let drafts = self.drafts();
        let id = self.id.as_deref().filter(|_| drafts);
        self.draft.poll(prw, id, now, shown || draft_shown);
        if self.flags.viewed && self.scroll.at_end {
            self.see(prw, self.last);
        }
        event
    }

    pub fn next_wait(&self, now: f64, look: ChatLook, draft_shown: bool) -> Option<f64> {
        let shown = look.every().is_some();
        let chat = (shown && self.id.is_some() && self.reading.is_none())
            .then(|| (self.next - now).max(0.0));
        let draft = self.draft.next_wait(
            now,
            self.id.is_some() && self.drafts(),
            shown || draft_shown,
        );
        [chat, draft].into_iter().flatten().reduce(f64::min)
    }

    fn sent(&mut self, result: Result<&ChatPressOutcome, &str>) {
        let Ok(outcome) = result else {
            if let Some(sending) = self.sending.take() {
                self.input.put_back(sending.held);
            }
            return;
        };
        let stored = outcome.stored_n;
        match self.sending.as_mut().filter(|_| stored.is_some()) {
            Some(sending) => {
                sending.stored = stored;
                sending.message.time.clear();
                sending.held.clear();
                self.input.gone.append(&mut sending.held.gone);
            }
            None => self.drop_sending(),
        }
    }

    fn answered_typed(
        &mut self,
        prw: &dyn Prw,
        doing: Doing,
        result: Result<(), String>,
    ) -> Option<ChatEvent> {
        let ok = result.is_ok();
        self.note = result.err().unwrap_or_default();
        self.read(prw);
        match doing {
            Doing::Needed(ask) => ok.then_some(ChatEvent::Needed(ask)),
            Doing::NeededDismissed => ok.then_some(ChatEvent::NeededDismissed),
            Doing::Open
            | Doing::Send
            | Doing::Say
            | Doing::Act(_)
            | Doing::Card
            | Doing::Seen { .. }
            | Doing::Clear
            | Doing::Widget(_)
            | Doing::Close(_) => None,
        }
    }

    fn answered(
        &mut self,
        prw: &dyn Prw,
        doing: Doing,
        result: &Result<ChatPressOutcome, String>,
    ) -> Option<ChatEvent> {
        let refusal = |res: &Result<ChatPressOutcome, String>| {
            res.as_ref().err().cloned().unwrap_or_default()
        };
        match doing {
            Doing::Open => {
                match result.as_ref().ok().and_then(|o| o.chat_id.as_deref()) {
                    Some(id) => {
                        self.id = Some(id.to_string());
                        self.read(prw);
                    }
                    None => self.note = refusal(result),
                }
                None
            }
            Doing::Send | Doing::Say => {
                self.sent(result.as_ref().map_err(String::as_str));
                if result.is_ok() {
                    self.scroll.at_end = true;
                    self.since = Some(-1);
                    self.note.clear();
                    self.read(prw);
                } else {
                    self.note = refusal(result);
                }
                None
            }
            Doing::Act(kind) => {
                self.note = refusal(result);
                self.read(prw);
                if kind == ChatAct::Undo {
                    self.draft.refresh();
                }
                None
            }
            Doing::Clear => {
                match result.as_ref().ok().and_then(|o| o.chat_id.as_deref()) {
                    Some(id) => self.cleared(prw, id),
                    None => self.note = refusal(result),
                }
                None
            }
            Doing::Card => {
                self.note = refusal(result);
                self.read(prw);
                None
            }
            Doing::Needed(ask) => {
                self.note = refusal(result);
                self.read(prw);
                result.is_ok().then_some(ChatEvent::Needed(ask))
            }
            Doing::NeededDismissed => {
                self.note = refusal(result);
                self.read(prw);
                result.is_ok().then_some(ChatEvent::NeededDismissed)
            }
            Doing::Widget(n) => {
                if let Some(shown) = self.surfaces.get_mut(&n) {
                    shown.sending = None;
                }
                self.note = refusal(result);
                self.read(prw);
                None
            }
            Doing::Close(n) => {
                if result.is_err() {
                    self.closing.remove(&n);
                }
                self.note = refusal(result);
                self.read(prw);
                None
            }
            Doing::Seen { n, before } => {
                if result.is_ok() {
                    if let Some(thread) = self.thread.as_mut() {
                        Arc::make_mut(thread).marks.unread = false;
                    }
                    Some(ChatEvent::Seen)
                } else {
                    if self.told == n {
                        self.owed = Some(before);
                    }
                    None
                }
            }
        }
    }
}
