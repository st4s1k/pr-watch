// What the window keeps of the New ticket chat's draft: the last `GET /api/newticket/draft` answer, what `prw` said to the last
// press on it, the folds of its diff you opened, and the reads and presses in flight. Nothing is written to Jira before a press of
// Create it; `prw` works out the draft, its diff and what Jira still needs.
use crate::draft::{Draft, Said};
use crate::prw::{Prw, Told};
use crate::query::Query;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// Seconds between reads of the draft while it shows.
const READ_EVERY: f64 = 3.0;

type Answer = Receiver<Told>;

/// A press in flight.
enum Doing {
    /// Create it, Create anyway or Update.
    Write,
    /// Taking a link off the draft.
    Unlink,
    /// The title typed in the view, as it was sent.
    Title(String),
}

/// What the draft keeps while the window runs. Nothing here is saved.
#[derive(Default)]
pub struct DraftState {
    pub shown: Option<Arc<Draft>>,
    /// What `prw` said to the last press: created, refused, a possible duplicate, or changed meanwhile.
    pub said: Option<Said>,
    /// The folds of the diff you opened, by their key.
    pub folds: HashSet<String>,
    /// The number of the newest change when the view opened: what was changed before is not news.
    pub noted: i64,
    /// The title as you type it, until it is kept.
    pub title: String,
    reading: Option<Answer>,
    again: bool,
    next: f64,
    pressing: Option<(Doing, Answer)>,
    version: Option<i64>,
}

impl DraftState {
    /// A press runs: its buttons wait.
    pub fn is_busy(&self) -> bool {
        self.pressing.is_some()
    }

    /// The ticket was created: it has no draft to read any more.
    pub fn is_created(&self) -> bool {
        self.said.as_ref().is_some_and(|said| said.ok)
    }

    /// The row shows when the session has put the draft in the thread, or a press has been answered.
    pub fn is_shown(&self) -> bool {
        self.said.is_some() || self.shown.as_ref().is_some_and(|draft| draft.ready)
    }

    /// Forgets the draft of a chat that is no longer open.
    pub fn forget(&mut self) {
        *self = DraftState::default();
    }

    /// The view opened: the change it finds is not news.
    pub fn note_opened(&mut self) {
        self.noted = self
            .shown
            .as_ref()
            .and_then(|draft| draft.change.as_ref())
            .map_or(0, |change| change.n);
    }

    /// Reads the draft of `chat`; asked while a read runs, it reads again once that one is in.
    pub fn read(&mut self, prw: &dyn Prw, chat: &str) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            let path = format!("/api/newticket/draft?chat={}", Query::encoded(chat));
            self.reading = Some(prw.tool_read(path));
        }
    }

    /// Something changed the draft (an Undo): it is read again at the next poll.
    pub fn refresh(&mut self) {
        self.again = true;
    }

    /// A press on the draft, with the version of the draft you saw so that `prw` can tell a stale one. One at a time.
    fn press(&mut self, prw: &dyn Prw, chat: &str, what: &str, doing: Doing, extra: Value) {
        let Some(shown) = self.shown.as_ref().filter(|_| self.pressing.is_none()) else {
            return;
        };
        let mut body = json!({"chat": chat, "version": shown.version});
        if let (Some(body), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
            body.extend(extra.clone());
        }
        let answer = prw.tool_post(format!("/api/newticket/{what}"), body);
        self.pressing = Some((doing, answer));
    }

    /// Create it, or Create anyway after a possible duplicate.
    pub fn create(&mut self, prw: &dyn Prw, chat: &str, anyway: bool) {
        let extra = if anyway {
            json!({"anyway": true})
        } else {
            json!({})
        };
        self.press(prw, chat, "create", Doing::Write, extra);
    }

    /// Update KEY, for an edit of a ticket already in Jira.
    pub fn update(&mut self, prw: &dyn Prw, chat: &str) {
        self.press(prw, chat, "update", Doing::Write, json!({}));
    }

    /// The × beside a link: it comes off the draft.
    pub fn unlink(&mut self, prw: &dyn Prw, chat: &str, key: &str) {
        self.press(prw, chat, "unlink", Doing::Unlink, json!({"key": key}));
    }

    /// The title you typed, kept when it changed. An empty one is refused at once and the field shows the title again.
    pub fn retitle(&mut self, prw: &dyn Prw, chat: &str, typed: &str) {
        let Some(shown) = &self.shown else { return };
        let summary = typed.trim();
        if summary == shown.summary {
            return;
        }
        if summary.is_empty() {
            self.said = Some(Said::refused("A title cannot be empty."));
            self.title = shown.summary.clone();
            return;
        }
        let doing = Doing::Title(summary.to_string());
        self.press(prw, chat, "title", doing, json!({"summary": summary}));
    }

    /// Takes what has come: a read's draft, a press's answer. While the draft shows (`shown`) and has no ticket made, it
    /// reads every few seconds.
    pub fn poll(&mut self, prw: &dyn Prw, chat: Option<&str>, now: f64, shown: bool) {
        if let Some(receiver) = &self.reading {
            let told = match receiver.try_recv() {
                Ok(told) => Some(told),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Told::failed(String::new())),
            };
            if let Some(told) = told {
                self.reading = None;
                self.next = now + READ_EVERY;
                self.took(&told);
            }
        }
        if let Some((_, receiver)) = &self.pressing {
            let told = match receiver.try_recv() {
                Ok(told) => Some(told),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Told::failed("Jira did not answer".into())),
            };
            if let Some(told) = told {
                if let Some((doing, _)) = self.pressing.take() {
                    self.answered(&doing, &told);
                }
                self.again = true;
            }
        }
        let Some(chat) = chat else { return };
        let due = shown && !self.is_created() && now >= self.next;
        if (self.again || due) && self.reading.is_none() {
            self.again = false;
            self.read(prw, chat);
        }
    }

    pub fn next_wait(&self, now: f64, chat_open: bool, shown: bool) -> Option<f64> {
        if !chat_open || self.reading.is_some() {
            return None;
        }
        if self.again {
            return Some(0.0);
        }
        (shown && !self.is_created()).then(|| (self.next - now).max(0.0))
    }

    fn took(&mut self, told: &Told) {
        let Some(draft) = Some(told)
            .filter(|told| told.ok)
            .and_then(|told| Draft::parse(&told.body).ok())
        else {
            return;
        };
        if self.version != Some(draft.version) {
            self.version = Some(draft.version);
            self.said = self.said.take().filter(|said| said.ok || said.changed);
        }
        if self.title.is_empty()
            || self.shown.as_ref().map(|old| &old.summary) != Some(&draft.summary)
        {
            self.title = draft.summary.clone();
        }
        self.shown = Some(Arc::new(draft));
    }

    fn answered(&mut self, doing: &Doing, told: &Told) {
        match doing {
            Doing::Write => self.said = Some(Said::of(told)),
            Doing::Unlink => {}
            Doing::Title(kept) => match (&mut self.shown, told.ok) {
                (Some(draft), true) => Arc::make_mut(draft).summary = kept.clone(),
                (shown, _) => {
                    self.said = Some(Said::of(told));
                    self.title = shown
                        .as_ref()
                        .map_or_else(String::new, |draft| draft.summary.clone());
                }
            },
        }
    }
}
