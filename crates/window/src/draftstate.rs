use crate::draft::{Draft, Said};
use crate::draftrow::DraftGo;
use crate::prw::{Prw, Told};
use crate::query::Query;
use crate::reading::Reading;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

const READ_EVERY: f64 = 3.0;

type Answer = Receiver<Told>;

pub enum DraftOut {
    Focus,
    Close,
    Undo(i64),
}

enum Doing {
    Write,
    Discard,
    Unlink,
    Title(String),
}

#[derive(Default)]
pub struct DraftState {
    pub shown: Option<Arc<Draft>>,
    pub said: Option<Said>,
    pub folds: HashSet<u64>,
    pub noted: i64,
    pub title: String,
    reading: Option<Answer>,
    again: bool,
    next: f64,
    pressing: Option<(Doing, Answer)>,
    version: Option<i64>,
}

impl DraftState {
    pub fn is_busy(&self) -> bool {
        self.pressing.is_some()
    }

    pub fn is_created(&self) -> bool {
        self.said.as_ref().is_some_and(|said| said.ok) && !self.is_ready()
    }

    pub fn is_ready(&self) -> bool {
        self.shown.as_ref().is_some_and(|draft| draft.ready)
    }

    pub fn is_shown(&self) -> bool {
        self.said.is_some() || self.is_ready()
    }

    pub fn note_opened(&mut self) {
        self.noted = self
            .shown
            .as_ref()
            .and_then(|draft| draft.change.as_ref())
            .map_or(0, |change| change.n);
    }

    pub fn read(&mut self, prw: &dyn Prw, chat: &str) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            let path = format!("/api/newticket/draft?chat={}", Query::encoded(chat));
            self.reading = Some(prw.tool_read(path));
        }
    }

    pub fn refresh(&mut self) {
        self.again = true;
    }

    fn press(&mut self, prw: &dyn Prw, chat: &str, what: &str, doing: Doing, extra: &Value) {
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

    pub fn create(&mut self, prw: &dyn Prw, chat: &str, anyway: bool) {
        let extra = if anyway {
            json!({"anyway": true})
        } else {
            json!({})
        };
        self.press(prw, chat, "create", Doing::Write, &extra);
    }

    pub fn update(&mut self, prw: &dyn Prw, chat: &str) {
        self.press(prw, chat, "update", Doing::Write, &json!({}));
    }

    pub fn discard(&mut self, prw: &dyn Prw, chat: &str) {
        self.press(prw, chat, "discard", Doing::Discard, &json!({}));
    }

    pub fn unlink(&mut self, prw: &dyn Prw, chat: &str, key: &str) {
        self.press(prw, chat, "unlink", Doing::Unlink, &json!({"key": key}));
    }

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
        self.press(prw, chat, "title", doing, &json!({"summary": summary}));
    }

    pub fn poll(&mut self, prw: &dyn Prw, chat: Option<&str>, now: f64, shown: bool) {
        if let Some(receiver) = &self.reading {
            if let Some(outcome) = Reading::<Told>::recv_raw(receiver) {
                let told = outcome.unwrap_or_else(|| Told::failed(""));
                self.reading = None;
                self.next = now + READ_EVERY;
                self.took(&told);
            }
        }
        if let Some((_, receiver)) = &self.pressing {
            if let Some(outcome) = Reading::<Told>::recv_raw(receiver) {
                let told = outcome.unwrap_or_else(|| Told::failed("Jira did not answer"));
                if let Some((doing, _)) = self.pressing.take() {
                    self.answered(&doing, &told);
                }
                self.again = true;
            }
        }
        let Some(chat) = chat else { return };
        let due = shown && now >= self.next;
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
        shown.then(|| (self.next - now).max(0.0))
    }

    fn took(&mut self, told: &Told) {
        let written = &told.body["written"];
        if !told.ok && written.is_object() && self.pressing.is_none() {
            self.said = Some(Said::written(written));
            self.written();
            return;
        }
        if !told.ok && !self.is_created() && self.pressing.is_none() && told.body["ok"] == false {
            self.clear();
            return;
        }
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
            self.title.clone_from(&draft.summary);
        }
        self.shown = Some(Arc::new(draft));
    }

    fn clear(&mut self) {
        self.shown = None;
        self.said = None;
        self.version = None;
        self.title.clear();
        self.reading = None;
    }

    fn written(&mut self) {
        self.reading = None;
        self.version = None;
        if let Some(draft) = &mut self.shown {
            Arc::make_mut(draft).ready = false;
        }
    }

    fn answered(&mut self, doing: &Doing, told: &Told) {
        match doing {
            Doing::Write => {
                self.said = Some(Said::of(told));
                if told.ok {
                    self.written();
                }
            }
            Doing::Discard => {
                if told.ok {
                    self.clear();
                } else {
                    self.said = Some(Said::of(told));
                }
            }
            Doing::Unlink => {}
            Doing::Title(kept) => match (&mut self.shown, told.ok) {
                (Some(draft), true) => Arc::make_mut(draft).summary.clone_from(kept),
                (shown, _) => {
                    self.said = Some(Said::of(told));
                    self.title = shown
                        .as_ref()
                        .map_or_else(String::new, |draft| draft.summary.clone());
                }
            },
        }
    }

    pub fn go(
        &mut self,
        go: DraftGo,
        prw: &dyn Prw,
        chat_id: &str,
        on_screen: bool,
    ) -> Option<DraftOut> {
        match go {
            DraftGo::Open => {
                if !on_screen {
                    self.note_opened();
                }
                return Some(DraftOut::Focus);
            }
            DraftGo::Create { anyway } => self.create(prw, chat_id, anyway),
            DraftGo::Update => self.update(prw, chat_id),
            DraftGo::Discard => {
                self.discard(prw, chat_id);
                return Some(DraftOut::Close);
            }
            DraftGo::Unlink(key) => self.unlink(prw, chat_id, &key),
            DraftGo::Title(typed) => self.retitle(prw, chat_id, &typed),
            DraftGo::Undo(n) => return Some(DraftOut::Undo(n)),
            DraftGo::Close => return Some(DraftOut::Close),
        }
        None
    }
}
