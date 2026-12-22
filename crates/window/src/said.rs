use crate::pending::Control;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    Check,
    Card(Vec<(Control, String)>),
    Errors,
    Merged,
    Rebase,
    Claim,
    WhatsNew,
}

#[derive(Debug, Default)]
pub struct Said {
    failed: Option<(Press, String)>,
    waiting: Option<(Press, String)>,
}

impl Said {
    pub fn answer(&mut self, press: Press, result: Result<String, String>) {
        match result {
            Ok(_) => self.worked(&press),
            Err(why) => self.failed(press, why),
        }
    }

    pub fn wait(&mut self, press: Press, words: &str) {
        self.waiting = Some((press, words.into()));
    }

    pub fn waiting(&self) -> Option<&str> {
        self.waiting.as_ref().map(|(_, words)| words.as_str())
    }

    pub fn failed(&mut self, press: Press, why: String) {
        self.stop_waiting(&press);
        self.failed = Some((press, why));
    }

    fn stop_waiting(&mut self, press: &Press) {
        if self
            .waiting
            .as_ref()
            .is_some_and(|(waits, _)| waits == press)
        {
            self.waiting = None;
        }
    }

    pub fn worked(&mut self, press: &Press) {
        self.stop_waiting(press);
        if self
            .failed
            .as_ref()
            .is_some_and(|(failed, _)| failed == press)
        {
            self.failed = None;
        }
    }

    pub fn close(&mut self) {
        self.failed = None;
    }

    pub fn words(&self) -> Option<&str> {
        self.failed.as_ref().map(|(_, why)| why.as_str())
    }
}
