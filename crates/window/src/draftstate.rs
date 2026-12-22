use crate::ask::Ask;
use crate::draft::{Draft, DraftPress, DraftRead, NamedDraft, Said};
use crate::draftrow::DraftGo;
use crate::fileopens::FileOpens;
use crate::prw::{CardAction, Prw};
use crate::reading::Reading;
use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

const READ_EVERY: f64 = 3.0;

pub enum DraftOut {
    Focus,
    Close,
    Discard(Box<Ask>),
    Undo(i64),
}

pub enum Discarded {
    Sent,
    Another(Box<Ask>),
    Nothing,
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
    reading: Option<Receiver<Result<DraftRead, String>>>,
    again: bool,
    next: f64,
    pressing: Option<(Doing, Receiver<Result<Said, String>>)>,
    version: Option<i64>,
    files: FileOpens,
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
            self.reading = Some(prw.newticket_draft(chat.to_string()));
        }
    }

    pub fn refresh(&mut self) {
        self.again = true;
    }

    fn press(&mut self, prw: &dyn Prw, chat: &str, doing: Doing, press: DraftPress) {
        let Some(shown) = self.shown.as_ref().filter(|_| self.pressing.is_none()) else {
            return;
        };
        let answer = prw.newticket_press(chat.to_string(), Some(shown.version), press);
        self.pressing = Some((doing, answer));
    }

    pub fn create(&mut self, prw: &dyn Prw, chat: &str, anyway: bool) {
        self.press(prw, chat, Doing::Write, DraftPress::Create { anyway });
    }

    pub fn update(&mut self, prw: &dyn Prw, chat: &str) {
        self.press(prw, chat, Doing::Write, DraftPress::Update);
    }

    pub fn discard(&mut self, prw: &dyn Prw, chat: &str, named: &NamedDraft) -> Discarded {
        if self.is_busy() || self.is_created() {
            return Discarded::Nothing;
        }
        match &self.shown {
            None => Discarded::Nothing,
            Some(shown) if shown.named() == *named => {
                self.press(prw, chat, Doing::Discard, DraftPress::Discard);
                Discarded::Sent
            }
            Some(shown) => Discarded::Another(Box::new(Self::question(shown, chat))),
        }
    }

    fn question(draft: &Draft, chat: &str) -> Ask {
        let named = draft.named();
        let sub = named.what_goes();
        let action = CardAction::DraftDiscard {
            chat: chat.to_string(),
            named,
        };
        Ask::new("Discard this draft?", &sub, "Discard", action)
    }

    fn ask_discard(&self, chat: &str) -> Option<Ask> {
        let draft = self.shown.as_ref().filter(|_| !self.is_busy())?;
        Some(Self::question(draft, chat))
    }

    pub fn unlink(&mut self, prw: &dyn Prw, chat: &str, key: &str) {
        self.press(
            prw,
            chat,
            Doing::Unlink,
            DraftPress::Unlink {
                key: key.to_string(),
            },
        );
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
        self.press(
            prw,
            chat,
            doing,
            DraftPress::Title {
                summary: summary.to_string(),
            },
        );
    }

    pub fn file_note(&self) -> &str {
        self.files.note()
    }

    pub fn poll(&mut self, prw: &dyn Prw, chat: Option<&str>, now: f64, shown: bool) {
        self.files.poll();
        if let Some(receiver) = &self.reading {
            if let Some(outcome) = Reading::<Result<DraftRead, String>>::recv_raw(receiver) {
                self.reading = None;
                self.next = now + READ_EVERY;
                if let Some(Ok(read)) = outcome {
                    self.took(read);
                }
            }
        }
        if let Some((_, receiver)) = &self.pressing {
            if let Some(outcome) = Reading::<Result<Said, String>>::recv_raw(receiver) {
                let said = match outcome {
                    Some(Ok(said)) => said,
                    Some(Err(why)) => Said::refused(&why),
                    None => Said::refused("Jira did not answer"),
                };
                if let Some((doing, _)) = self.pressing.take() {
                    self.answered(&doing, said);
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

    fn took(&mut self, read: DraftRead) {
        match read {
            DraftRead::Draft(data) => {
                let draft = Draft::from_answer(*data);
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
            DraftRead::Written(written) => {
                if self.pressing.is_none() {
                    self.said = Some(Said::written(written));
                    self.written();
                }
            }
            DraftRead::Missing => {
                if !self.is_created() && self.pressing.is_none() {
                    self.clear();
                }
            }
        }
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

    fn answered(&mut self, doing: &Doing, said: Said) {
        let ok = said.ok;
        match doing {
            Doing::Write => {
                self.said = Some(said);
                if ok {
                    self.written();
                }
            }
            Doing::Discard => {
                if ok {
                    self.clear();
                } else {
                    self.said = Some(said);
                }
            }
            Doing::Unlink => {
                if !ok {
                    self.said = Some(said);
                }
            }
            Doing::Title(kept) => match (&mut self.shown, ok) {
                (Some(draft), true) => Arc::make_mut(draft).summary.clone_from(kept),
                (shown, _) => {
                    self.said = Some(said);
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
                return self
                    .ask_discard(chat_id)
                    .map(|ask| DraftOut::Discard(Box::new(ask)));
            }
            DraftGo::Unlink(key) => self.unlink(prw, chat_id, &key),
            DraftGo::Title(typed) => self.retitle(prw, chat_id, &typed),
            DraftGo::Undo(n) => return Some(DraftOut::Undo(n)),
            DraftGo::Close => return Some(DraftOut::Close),
            DraftGo::File(path) => self.files.open(prw, path),
        }
        None
    }
}
