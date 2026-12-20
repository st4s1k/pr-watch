use crate::prw::Told;
use crate::reading::Reading;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;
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
            if let Some(outcome) = Reading::<Told>::recv_raw(receiver) {
                let told =
                    outcome.unwrap_or_else(|| Told::failed("Reading ended without an answer"));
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
            match Reading::<Told>::recv_raw(&receiver) {
                Some(Some(told)) => done.push((key, told)),
                None => flying.push((key, receiver)),
                Some(None) => done.push((key, Told::failed("The press ended without an answer"))),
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

pub struct TypedFeed<T> {
    pub answer: Option<Arc<T>>,
    pub failed: Option<String>,
    reading: Option<Receiver<Result<T, String>>>,
    again: bool,
    asked: bool,
}

impl<T> Default for TypedFeed<T> {
    fn default() -> Self {
        TypedFeed {
            answer: None,
            failed: None,
            reading: None,
            again: false,
            asked: false,
        }
    }
}

impl<T> TypedFeed<T> {
    pub fn ensure(&mut self, read: impl FnOnce() -> Receiver<Result<T, String>>) {
        if !self.asked {
            self.asked = true;
            self.reading = Some(read());
        }
    }

    pub fn reread(&mut self, read: impl FnOnce() -> Receiver<Result<T, String>>) {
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

    pub fn poll(&mut self, read: impl FnOnce() -> Receiver<Result<T, String>>) -> bool {
        let mut landed = false;
        if let Some(receiver) = &self.reading {
            if let Some(outcome) = Reading::<Result<T, String>>::recv_raw(receiver) {
                let result =
                    outcome.unwrap_or_else(|| Err("Reading ended without an answer".into()));
                self.reading = None;
                landed = match result {
                    Ok(answer) => {
                        self.answer = Some(Arc::new(answer));
                        self.failed = None;
                        true
                    }
                    Err(why) => {
                        self.failed = Some(why);
                        false
                    }
                };
            }
        }
        if self.reading.is_none() && std::mem::take(&mut self.again) {
            self.reading = Some(read());
        }
        landed
    }
}

pub struct TypedPresses<R> {
    flying: Vec<(String, Receiver<Result<R, String>>)>,
    says: BTreeMap<String, Said>,
}

impl<R> Default for TypedPresses<R> {
    fn default() -> Self {
        TypedPresses {
            flying: Vec::new(),
            says: BTreeMap::new(),
        }
    }
}

impl<R> TypedPresses<R> {
    pub fn send(&mut self, key: &str, send: impl FnOnce() -> Receiver<Result<R, String>>) -> bool {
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

    pub fn poll_with(&mut self, words: impl Fn(&R) -> String) -> Vec<(String, Result<R, String>)> {
        self.poll_checked_with(|value| (true, words(value)))
    }

    pub fn poll_checked_with(
        &mut self,
        check: impl Fn(&R) -> (bool, String),
    ) -> Vec<(String, Result<R, String>)> {
        let mut done = Vec::new();
        let mut flying = Vec::with_capacity(self.flying.len());
        for (key, receiver) in std::mem::take(&mut self.flying) {
            match Reading::<Result<R, String>>::recv_raw(&receiver) {
                Some(Some(result)) => done.push((key, result)),
                None => flying.push((key, receiver)),
                Some(None) => done.push((key, Err("The press ended without an answer".into()))),
            }
        }
        self.flying = flying;
        for (key, result) in &done {
            let said = match result {
                Ok(value) => {
                    let (ok, words) = check(value);
                    Said { ok, words }
                }
                Err(why) => Said {
                    ok: false,
                    words: why.clone(),
                },
            };
            self.says.insert(key.clone(), said);
        }
        done
    }
}

impl<R: ToString> TypedPresses<R> {
    pub fn poll(&mut self) -> Vec<(String, Result<R, String>)> {
        self.poll_with(ToString::to_string)
    }
}
