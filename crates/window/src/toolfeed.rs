// What the Settings tools keep of what `prw` answers: `Feed` is one tool's last answer with the read that brings it (one read in
// flight at a time, one more after it when asked meanwhile), and `Presses` the presses in flight with the words each left
// under its control. A tool draws what the feed holds and sends what a press asks; it works out nothing.
use crate::prw::Told;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// One tool's answer and its read.
pub struct Feed<T> {
    pub answer: Option<T>,
    /// Why the last read did not come, shown until one does.
    pub failed: Option<String>,
    reading: Option<Receiver<Told>>,
    /// A read asked for while another ran: it goes out when that one is in.
    again: bool,
    /// Whether the first read was asked for.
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
    /// Reads once, the first time it is asked for.
    pub fn ensure(&mut self, read: impl FnOnce() -> Receiver<Told>) {
        if !self.asked {
            self.asked = true;
            self.reading = Some(read());
        }
    }

    /// Reads now, or after the read in flight.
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

    /// Takes the answer that came and goes on with a read asked meanwhile; whether a new answer landed.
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

    /// An answer taken: it reads into the tool's type, or it says why it did not.
    pub fn take(&mut self, told: &Told) -> bool {
        if !told.ok {
            self.failed = Some(told.message());
            return false;
        }
        match told.read::<T>("") {
            Ok(answer) => {
                self.answer = Some(answer);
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

/// What a press said: whether it was done, and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub ok: bool,
    pub words: String,
}

/// The presses of a tool in flight, each under the key of the control it came from, and what the last one of each key said.
#[derive(Default)]
pub struct Presses {
    flying: Vec<(String, Receiver<Told>)>,
    says: BTreeMap<String, Said>,
}

impl Presses {
    /// Sends the press under `key`; one press of a key at a time (a second is not sent). Its words clear.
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

    /// What the last press of `key` said.
    pub fn said(&self, key: &str) -> Option<&Said> {
        self.says.get(key)
    }

    /// Forgets what `key` said.
    pub fn forget(&mut self, key: &str) {
        self.says.remove(key);
    }

    /// The presses that finished, each with its key and what `prw` answered; their words are kept under the key.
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
