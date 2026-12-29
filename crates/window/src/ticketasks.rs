use crate::fileopens::FileOpens;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses, Said};
pub use prw_answers::instructions::TicketDraftFile as Draft;
pub use prw_answers::newticket::{AskPress, NeededAnswer, NeededAsk, NeededHow, NeededOpened};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
pub struct TicketAsks {
    pub needed: Feed<NeededAnswer>,
    drafts: BTreeMap<String, Feed<Draft>>,
    to_read: Vec<(String, String)>,
    presses: Presses<Option<NeededOpened>>,
    outbox: Vec<AskPress>,
    opened: Vec<String>,
    changed: bool,
    to_open: Vec<(String, PathBuf)>,
    files: BTreeMap<String, FileOpens>,
}

impl TicketAsks {
    pub fn take_opened(&mut self) -> Vec<String> {
        std::mem::take(&mut self.opened)
    }

    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    pub fn open_chat(&mut self, ask: String) {
        self.opened.push(ask);
    }

    pub fn read_needed(&mut self, prw: &dyn Prw) {
        self.needed.reread(|| prw.needed_asks());
    }

    pub fn press(&mut self, press: AskPress) {
        self.outbox.push(press);
    }

    pub fn said(&self, id: &str) -> Option<&Said> {
        self.presses.said(id)
    }

    pub fn forget(&mut self, id: &str) {
        self.presses.forget(id);
    }

    pub fn is_pressing(&self, id: &str) -> bool {
        self.presses.is_flying(id)
    }

    pub fn draft(&self, key: &str, name: &str) -> Option<&Feed<Draft>> {
        self.drafts.get(&Self::draft_id(key, name))
    }

    pub fn want_draft(&mut self, key: &str, name: &str) {
        let id = Self::draft_id(key, name);
        let pending = self.to_read.iter().any(|(k, n)| k == key && n == name);
        if !self.drafts.contains_key(&id) && !pending {
            self.to_read.push((key.to_string(), name.to_string()));
        }
    }

    pub fn forget_failed_draft(&mut self, key: &str, name: &str) {
        let id = Self::draft_id(key, name);
        if self
            .drafts
            .get(&id)
            .is_some_and(|feed| feed.failed.is_some() && feed.answer.is_none())
        {
            self.drafts.remove(&id);
        }
    }

    pub fn open_file(&mut self, key: &str, name: &str, path: PathBuf) {
        self.to_open.push((Self::draft_id(key, name), path));
    }

    pub fn file_note(&self, key: &str, name: &str) -> &str {
        self.files
            .get(&Self::draft_id(key, name))
            .map_or("", FileOpens::note)
    }

    fn draft_id(key: &str, name: &str) -> String {
        format!("{key}/{name}")
    }

    pub fn flush(&mut self, prw: &dyn Prw) {
        for press in std::mem::take(&mut self.outbox) {
            let id = press.id();
            self.presses.send(&id, || prw.needed_press(press));
        }
        for (key, name) in std::mem::take(&mut self.to_read) {
            let id = Self::draft_id(&key, &name);
            self.drafts
                .entry(id)
                .or_default()
                .ensure(|| prw.ticket_draft(key, name));
        }
        for (id, path) in std::mem::take(&mut self.to_open) {
            self.files.entry(id).or_default().open(prw, path);
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        let never = crate::prw::never;
        for feed in self.drafts.values_mut() {
            feed.poll(never);
        }
        for files in self.files.values_mut() {
            files.poll();
        }
        self.needed.poll(|| prw.needed_asks());
        let done = self.presses.poll_with(|_| String::new());
        let mut went = false;
        for (id, result) in &done {
            if let Ok(opened) = result {
                went = true;
                if let (Some(ask), Some(chat)) = (id.strip_prefix("needed "), opened.as_ref()) {
                    if !chat.chat_id.is_empty() {
                        self.open_chat(ask.to_string());
                    }
                }
            }
        }
        if went {
            self.changed = true;
            self.read_needed(prw);
        }
        went
    }
}
