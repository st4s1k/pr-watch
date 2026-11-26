// What the window keeps of the chat dock: the chat open and its last thread (`GET /api/chat`, every few seconds while the pane
// shows), what you have seen of it (the "New" divider and the "↓ new" button), the box, what `prw` refused, and the calls in
// flight. A send, Stop, End chat session and Undo go to `prw` as the page sends them; `prw` keeps what you have seen in the
// chat's folder, so the phone and the ticket's Chat button know it. One chat at a time, as the page's side column.
use crate::chat::{ChatRecord, Thread, NEW_TICKET, TICKET};
use crate::chatinput::ChatInput;
use crate::draftstate::DraftState;
use crate::prw::{Prw, Told};
use crate::query::Query;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// Seconds between reads of the thread while the pane shows.
const READ_EVERY: f64 = 3.0;

type Answer = Receiver<Told>;

/// A use of the chat: which chat opens, and what the pane is titled.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatUse {
    pub spec: &'static str,
    pub args: Value,
    pub title: String,
}

impl ChatUse {
    /// The chat that drafts a Jira ticket.
    pub fn new_ticket() -> ChatUse {
        ChatUse {
            spec: NEW_TICKET,
            args: json!({}),
            title: NEW_TICKET.into(),
        }
    }

    /// The chat that drafts the ticket a session asked for (the ask's `id`): `prw` opened it with the press, so opening it again
    /// is the same chat.
    pub fn needed(ask: &str) -> ChatUse {
        ChatUse {
            spec: NEW_TICKET,
            args: json!({"needed": ask}),
            title: NEW_TICKET.into(),
        }
    }

    /// The chat of one ticket, with its own session.
    pub fn ticket(key: &str) -> ChatUse {
        ChatUse {
            spec: TICKET,
            args: json!({"key": key}),
            title: format!("Chat \u{b7} {key}"),
        }
    }
}

/// A call in flight, and what its answer does.
enum Doing {
    Open,
    Send,
    /// Stop, End chat session, Undo: the chat's own call, one at a time.
    Act(&'static str),
    /// A button of a card of the Ticket chat.
    Card(&'static str),
    Seen,
}

struct Pressing {
    doing: Doing,
    answer: Answer,
}

/// What an answer asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    Ended,
    /// A card sent you to My tickets: the ticket it opened is there.
    Tickets,
}

/// The chat dock while the window runs. Nothing here is saved.
pub struct ChatState {
    pub using: Option<ChatUse>,
    pub id: Option<String>,
    pub thread: Option<Arc<Thread>>,
    pub failed: Option<String>,
    /// What `prw` refused, under the thread.
    pub note: String,
    pub input: ChatInput,
    pub draft: DraftState,
    /// The thread is scrolled to its end, as far as the last frame says.
    pub at_end: bool,
    /// A message came while you were reading above: "↓ new".
    pub away: bool,
    /// "↓ new" was pressed: the next frame scrolls down.
    pub scroll_down: bool,
    /// What you typed in a chat you left, by its id.
    kept: BTreeMap<String, String>,
    reading: Option<Answer>,
    again: bool,
    next: f64,
    pressing: Vec<Pressing>,
    /// The last number told to `prw` as seen.
    told: i64,
    /// What `prw` said you had seen when the chat opened: the "New" stays until you send.
    since: Option<i64>,
    seen: Option<i64>,
    last: i64,
    /// The end of the thread was in view and `prw` has not been told: it is, at the next poll.
    owed: Option<i64>,
}

impl Default for ChatState {
    fn default() -> Self {
        ChatState {
            using: None,
            id: None,
            thread: None,
            failed: None,
            note: String::new(),
            input: ChatInput::default(),
            draft: DraftState::default(),
            at_end: true,
            away: false,
            scroll_down: false,
            kept: BTreeMap::new(),
            reading: None,
            again: false,
            next: 0.0,
            pressing: Vec::new(),
            told: 0,
            since: None,
            seen: None,
            last: 0,
            owed: None,
        }
    }
}

impl ChatState {
    /// The chat is being opened.
    pub fn is_opening(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Open))
    }

    /// A send runs: Send waits.
    pub fn is_sending(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Send))
    }

    fn is_acting(&self) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Act(_)))
    }

    pub fn is_ending(&self) -> bool {
        self.acts("/api/chat/close")
    }

    pub fn is_stopping(&self) -> bool {
        self.acts("/api/chat/stop")
    }

    fn acts(&self, path: &str) -> bool {
        self.pressing
            .iter()
            .any(|pressing| matches!(pressing.doing, Doing::Act(at) if at == path))
    }

    pub fn record(&self) -> Option<&ChatRecord> {
        self.thread.as_ref().map(|thread| &thread.chat)
    }

    pub fn drafts(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| thread.has_draft())
    }

    fn is_new_ticket(&self) -> bool {
        self.using
            .as_ref()
            .is_some_and(|using| using.spec == NEW_TICKET)
    }

    /// What the pane is titled.
    pub fn title(&self) -> String {
        self.using
            .as_ref()
            .map_or_else(|| "Chat".to_string(), |using| using.title.clone())
    }

    /// Opens the chat of `using`; the one open already for another use is left, its draft words kept.
    pub fn open(&mut self, prw: &dyn Prw, using: ChatUse) {
        if self.using.as_ref() == Some(&using) && (self.id.is_some() || self.is_opening()) {
            return;
        }
        self.leave();
        let body = json!({"spec": using.spec, "args": using.args});
        self.using = Some(using);
        let answer = prw.tool_post("/api/chat/open".into(), body);
        self.pressing.push(Pressing {
            doing: Doing::Open,
            answer,
        });
    }

    /// Leaves the chat open: what you typed is kept for it, and nothing of it stays on screen.
    fn leave(&mut self) {
        if let Some(id) = self.id.take() {
            if !self.input.text.is_empty() {
                self.kept.insert(id, std::mem::take(&mut self.input.text));
            }
        }
        *self = ChatState {
            kept: std::mem::take(&mut self.kept),
            ..ChatState::default()
        };
    }

    /// The chat is over for the window: the pane goes, and the chat is forgotten.
    pub fn close(&mut self) {
        self.leave();
    }

    /// Reads the thread; asked while a read runs, it reads again once that one is in.
    pub fn read(&mut self, prw: &dyn Prw) {
        let Some(id) = &self.id else { return };
        if self.reading.is_some() {
            self.again = true;
        } else {
            let path = format!("/api/chat?id={}", Query::encoded(id));
            self.reading = Some(prw.tool_read(path));
        }
    }

    fn post(&mut self, prw: &dyn Prw, path: &str, doing: Doing, extra: Value) {
        let Some(id) = &self.id else { return };
        let mut body = json!({"id": id});
        if let (Some(body), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
            body.extend(extra.clone());
        }
        let answer = prw.tool_post(path.into(), body);
        self.pressing.push(Pressing { doing, answer });
    }

    /// Send: the words and what goes with them, when the box is on and no send runs.
    pub fn send(&mut self, prw: &dyn Prw) {
        let off = self.record().is_some_and(|chat| !chat.off().is_empty());
        if !self.input.ready(off, self.is_sending()) {
            return;
        }
        let body = self.input.body();
        self.post(prw, "/api/chat/send", Doing::Send, body);
    }

    /// Send again, or Start the session and send: the session starts first and what could not go goes.
    pub fn start_again(&mut self, prw: &dyn Prw) {
        if !self.is_sending() {
            self.post(prw, "/api/chat/send", Doing::Send, json!({"start": true}));
        }
    }

    /// The chat's own call (Stop, End chat session, Undo), one at a time.
    pub fn act(&mut self, prw: &dyn Prw, path: &'static str, extra: Value) {
        if !self.is_acting() {
            self.post(prw, path, Doing::Act(path), extra);
        }
    }

    /// Undo on message `n`.
    pub fn undo(&mut self, prw: &dyn Prw, n: i64) {
        self.act(prw, "/api/chat/undo", json!({"n": n}));
    }

    /// A button of a card the session put in the Ticket chat.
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
        let (path, body) = match label {
            "Build it" => ("/api/tickets/build", json!({"key": build})),
            "Not needed" => (
                "/api/newticket/needed/dismiss",
                json!({"id": message.fields.id}),
            ),
            "Open a ticket\u{2026}" => (
                "/api/newticket/needed/open",
                json!({"id": message.fields.id, "how": "open"}),
            ),
            "Chat about it" => (
                "/api/newticket/needed/open",
                json!({"id": message.fields.id, "how": "chat"}),
            ),
            _ => return,
        };
        let answer = prw.tool_post(path.into(), body);
        self.pressing.push(Pressing {
            doing: Doing::Card(path),
            answer,
        });
    }

    /// You have read up to message `n`: told to `prw` once for each number.
    pub fn mark(&mut self, prw: &dyn Prw, n: i64) {
        if n <= self.told || self.id.is_none() {
            return;
        }
        self.told = n;
        self.post(prw, "/api/chat/seen", Doing::Seen, json!({"n": n}));
    }

    /// The thread's last frame: whether it ends in view. At its end you have seen everything, a "↓ new" goes and `prw` is told at
    /// the next poll.
    pub fn scrolled(&mut self, at_end: bool) {
        self.at_end = at_end;
        if at_end {
            self.away = false;
            self.seen = Some(self.last);
            self.owed = Some(self.last).filter(|last| *last > self.told);
        }
    }

    /// The number of the message the "New" divider stands before: the first of the session's after what you had seen, while
    /// that is something.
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
            .find(|message| message.n > seen && !message.is_yours())
            .map(|message| message.n)
    }

    fn loaded(&mut self, prw: &dyn Prw, thread: Thread) {
        let last = thread.last();
        if self.since.is_none() && thread.seen.is_some_and(|seen| seen < last) {
            self.since = thread.seen;
        }
        self.seen = match self.seen {
            None => Some(thread.seen.unwrap_or(last)),
            Some(_) if self.at_end => Some(last),
            old => old,
        };
        if last > self.last {
            self.away = !self.at_end;
            self.last = last;
        }
        self.thread = Some(Arc::new(thread));
        if self.at_end {
            self.mark(prw, last);
        }
    }

    /// Takes the answers that have come: the thread, the opened chat, each press. Reads again every few seconds while the pane
    /// shows (`shown`); the draft is read with it while a chat that drafts is open. What an answer asks of the window comes back.
    pub fn poll(
        &mut self,
        prw: &dyn Prw,
        now: f64,
        shown: bool,
        draft_shown: bool,
    ) -> Option<ChatEvent> {
        let mut event = None;
        if let Some(n) = self.owed.take() {
            self.mark(prw, n);
        }
        if let Some(receiver) = &self.reading {
            let told = match receiver.try_recv() {
                Ok(told) => Some(told),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Told::failed(
                    "Reading the chat ended without an answer".into(),
                )),
            };
            if let Some(told) = told {
                self.reading = None;
                self.next = now + READ_EVERY;
                match Some(&told)
                    .filter(|told| told.ok)
                    .map(|told| Thread::parse(&told.body))
                {
                    Some(Ok(thread)) => {
                        self.failed = None;
                        self.loaded(prw, thread);
                    }
                    Some(Err(why)) => self.failed = Some(format!("could not read the chat: {why}")),
                    None => self.failed = Some(told.message()),
                }
            }
        }
        for pressing in std::mem::take(&mut self.pressing) {
            match pressing.answer.try_recv() {
                Ok(told) => event = self.answered(prw, pressing.doing, &told).or(event),
                Err(TryRecvError::Empty) => self.pressing.push(pressing),
                Err(TryRecvError::Disconnected) => {
                    let told = Told::failed("prw did not answer".into());
                    event = self.answered(prw, pressing.doing, &told).or(event);
                }
            }
        }
        if self.id.is_some()
            && self.reading.is_none()
            && (self.again || (shown && now >= self.next))
        {
            self.again = false;
            self.read(prw);
        }
        let drafts = self.drafts();
        let id = self.id.as_deref().filter(|_| drafts);
        self.draft.poll(prw, id, now, shown || draft_shown);
        event
    }

    /// Seconds until the next read is due while a pane of the chat shows; none while a read runs or no chat is open.
    pub fn next_wait(&self, now: f64, shown: bool, draft_shown: bool) -> Option<f64> {
        let chat = (shown && self.id.is_some() && self.reading.is_none())
            .then(|| (self.next - now).max(0.0));
        let draft = self.draft.next_wait(
            now,
            self.id.is_some() && self.drafts(),
            shown || draft_shown,
        );
        [chat, draft].into_iter().flatten().reduce(f64::min)
    }

    fn answered(&mut self, prw: &dyn Prw, doing: Doing, told: &Told) -> Option<ChatEvent> {
        let refusal = |told: &Told| {
            if told.ok {
                String::new()
            } else {
                told.message()
            }
        };
        match doing {
            Doing::Open => {
                match told.body["chat"]["id"].as_str().filter(|_| told.ok) {
                    Some(id) => {
                        self.id = Some(id.to_string());
                        if let Some(kept) = self.kept.remove(id) {
                            self.input.text = kept;
                        }
                        self.read(prw);
                    }
                    None => self.note = refusal(told),
                }
                None
            }
            Doing::Send => {
                if told.ok {
                    self.input.clear();
                    self.at_end = true;
                    self.since = Some(-1);
                    self.note.clear();
                    self.read(prw);
                } else {
                    self.note = refusal(told);
                }
                None
            }
            Doing::Act(path) => {
                self.note = refusal(told);
                self.read(prw);
                if path == "/api/chat/undo" {
                    self.draft.refresh();
                }
                (path == "/api/chat/close" && told.ok && self.is_new_ticket())
                    .then_some(ChatEvent::Ended)
            }
            Doing::Card(path) => {
                self.note = refusal(told);
                self.read(prw);
                (told.ok && path.ends_with("/open")).then_some(ChatEvent::Tickets)
            }
            Doing::Seen => None,
        }
    }
}
