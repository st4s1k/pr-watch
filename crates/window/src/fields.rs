use crate::prw::Prw;
use crate::reading::Reading as PollReading;
pub use prw_answers::fields::{FieldKind, FieldModels, FieldPart, FieldSetting, Fields, ModelList};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

type Reading = Receiver<Result<Fields, String>>;

#[derive(Default)]
pub struct FieldsState {
    pub answer: Option<Arc<Fields>>,
    pub failed: Option<String>,
    pub find: String,
    asked: String,
    found: String,
    reading: Option<Reading>,
    again: bool,
}

impl FieldsState {
    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.ask(prw);
        }
    }

    fn ask(&mut self, prw: &dyn Prw) {
        self.asked.clone_from(&self.find);
        self.reading = Some(prw.fields_found(self.asked.clone()));
    }

    pub fn found(&self) -> &str {
        &self.found
    }

    pub fn read_found(&mut self, find: String, prw: &dyn Prw) {
        self.find = find;
        self.read(prw);
    }

    pub fn value(&self, key: &str) -> Option<&str> {
        self.answer
            .as_ref()?
            .part(key)
            .map(|part| part.value.as_str())
    }

    pub fn is_chosen(&self, key: &str) -> bool {
        self.answer
            .as_ref()
            .and_then(|fields| fields.part(key))
            .is_some_and(|part| !part.kind.is_typed())
    }

    pub fn patch(&mut self, key: &str, value: &str) {
        if let Some(part) = self
            .answer
            .as_mut()
            .and_then(|fields| Arc::make_mut(fields).part_mut(key))
        {
            part.value = value.to_string();
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        if let Some(receiver) = &self.reading {
            if let Some(result) = PollReading::recv(receiver, "Reading settings") {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        self.failed = None;
                        self.answer = Some(Arc::new(answer));
                        self.found.clone_from(&self.asked);
                    }
                    Err(why) => {
                        self.failed = Some(why);
                    }
                }
            }
        }
        if self.reading.is_none() && std::mem::take(&mut self.again) {
            self.ask(prw);
        }
    }
}
