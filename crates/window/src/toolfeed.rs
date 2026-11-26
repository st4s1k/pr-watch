use crate::prw::Told;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

pub struct Feed<T> {
    pub answer: Option<Arc<T>>,
    pub failed: Option<String>,
    reading: Option<Receiver<Told>>,
    again: bool,
    asked: bool,
}

impl<T> Default for Feed<T> {
    fn default() -> Self {
        Feed {
            answer: None,
            failed: None,
            reading: None,
            again: false,
            asked: false,
        }
    }
}

impl<T: DeserializeOwned> Feed<T> {
    pub fn ensure(&mut self, read: impl FnOnce() -> Receiver<Told>) {
        if !self.asked {
            self.asked = true;
            self.reading = Some(read());
        }
    }

    pub fn reread(&mut self, read: impl FnOnce() -> Receiver<Told>) {
        self.asked = true;
        if self.reading.is_some() {
            self.again = true;
        } else {
            self.reading = Some(read());
        }
    }

    pub fn is_busy(&self) -> bool {
        self.reading.is_some() || self.again
    }

    pub fn poll(&mut self, read: impl FnOnce() -> Receiver<Told>) -> bool {
        let mut landed = false;
        if let Some(receiver) = &self.reading {
            let told = match receiver.try_recv() {
                Ok(told) => Some(told),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Told::failed("Reading ended without an answer".into()))
                }
            };
            if let Some(told) = told {
                self.reading = None;
                landed = self.take(&told);
            }
        }
        if self.reading.is_none() && std::mem::take(&mut self.again) {
            self.reading = Some(read());
        }
        landed
    }

    pub fn take(&mut self, told: &Told) -> bool {
        if !told.ok {
            self.failed = Some(told.message());
            return false;
        }
        match told.read::<T>("") {
            Ok(answer) => {
                self.answer = Some(Arc::new(answer));
                self.failed = None;
                true
            }
            Err(why) => {
                self.failed = Some(why.to_string());
                false
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub ok: bool,
    pub words: String,
}

#[derive(Default)]
pub struct Presses {
    flying: Vec<(String, Receiver<Told>)>,
    says: BTreeMap<String, Said>,
}

impl Presses {
    pub fn send(&mut self, key: &str, send: impl FnOnce() -> Receiver<Told>) -> bool {
        if self.is_flying(key) {
            return false;
        }
        self.says.remove(key);
        self.flying.push((key.to_string(), send()));
        true
    }

    pub fn is_flying(&self, key: &str) -> bool {
        self.flying.iter().any(|(kept, _)| kept == key)
    }

    pub fn is_busy(&self) -> bool {
        !self.flying.is_empty()
    }

    pub fn said(&self, key: &str) -> Option<&Said> {
        self.says.get(key)
    }

    pub fn forget(&mut self, key: &str) {
        self.says.remove(key);
    }

    pub fn poll(&mut self) -> Vec<(String, Told)> {
        let mut done = Vec::new();
        let mut flying = Vec::with_capacity(self.flying.len());
        for (key, receiver) in std::mem::take(&mut self.flying) {
            match receiver.try_recv() {
                Ok(told) => done.push((key, told)),
                Err(TryRecvError::Empty) => flying.push((key, receiver)),
                Err(TryRecvError::Disconnected) => done.push((
                    key,
                    Told::failed("The press ended without an answer".into()),
                )),
            }
        }
        self.flying = flying;
        for (key, told) in &done {
            self.says.insert(
                key.clone(),
                Said {
                    ok: told.ok,
                    words: told.message(),
                },
            );
        }
        done
    }
}
