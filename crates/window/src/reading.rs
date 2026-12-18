use std::sync::mpsc::{Receiver, TryRecvError};

pub struct Reading<T> {
    what: &'static str,
    receiver: Option<Receiver<Result<T, String>>>,
    again: bool,
    answer: Option<T>,
    failed: Option<String>,
}

impl<T> Default for Reading<T> {
    fn default() -> Self {
        Self::new("Reading")
    }
}

impl<T> Reading<T> {
    pub fn new(what: &'static str) -> Self {
        Reading {
            what,
            receiver: None,
            again: false,
            answer: None,
            failed: None,
        }
    }

    pub fn ask(&mut self, start: impl FnOnce() -> Receiver<Result<T, String>>) {
        if self.receiver.is_some() {
            self.again = true;
        } else {
            self.receiver = Some(start());
        }
    }

    pub fn ask_as(
        &mut self,
        what: &'static str,
        start: impl FnOnce() -> Receiver<Result<T, String>>,
    ) {
        self.what = what;
        self.ask(start);
    }

    pub fn replace(&mut self, rx: Receiver<Result<T, String>>) {
        self.again = false;
        self.receiver = Some(rx);
    }

    pub fn replace_as(&mut self, what: &'static str, rx: Receiver<Result<T, String>>) {
        self.what = what;
        self.replace(rx);
    }

    pub fn cancel(&mut self) {
        self.receiver = None;
        self.again = false;
    }

    pub fn mark_again(&mut self) {
        self.again = true;
    }

    pub fn poll_once(&mut self) -> Option<&T> {
        let result = self.take()?;
        match result {
            Ok(answer) => {
                self.failed = None;
                self.answer = Some(answer);
                self.answer.as_ref()
            }
            Err(why) => {
                self.failed = Some(why);
                None
            }
        }
    }

    pub fn poll(&mut self, retry: impl FnOnce() -> Receiver<Result<T, String>>) -> Option<&T> {
        let landed = self.poll_once().is_some();
        self.retry_if_again(retry);
        if landed {
            self.answer.as_ref()
        } else {
            None
        }
    }

    pub fn take(&mut self) -> Option<Result<T, String>> {
        let receiver = self.receiver.as_ref()?;
        let result = Reading::recv(receiver, self.what)?;
        self.receiver = None;
        Some(result)
    }

    pub fn retry_if_again(&mut self, start: impl FnOnce() -> Receiver<Result<T, String>>) {
        if self.receiver.is_none() && std::mem::take(&mut self.again) {
            self.receiver = Some(start());
        }
    }

    pub fn recv_raw<U>(receiver: &Receiver<U>) -> Option<Option<U>> {
        match receiver.try_recv() {
            Ok(value) => Some(Some(value)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(None),
        }
    }

    pub fn answer(&self) -> Option<&T> {
        self.answer.as_ref()
    }

    pub fn answer_mut(&mut self) -> Option<&mut T> {
        self.answer.as_mut()
    }

    pub fn set_answer(&mut self, answer: Option<T>) {
        self.answer = answer;
    }

    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    pub fn set_failed(&mut self, failed: Option<String>) {
        self.failed = failed;
    }

    pub fn is_reading(&self) -> bool {
        self.receiver.is_some()
    }

    pub fn has_again(&self) -> bool {
        self.again
    }
}

impl Reading<()> {
    pub fn recv<U>(
        receiver: &Receiver<Result<U, String>>,
        what: &str,
    ) -> Option<Result<U, String>> {
        match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(format!("{what} ended without an answer"))),
        }
    }
}
