use crate::prw::Prw;
use crate::reading::Reading;
use crate::said::{Press, Said};
use crate::whatsnew::WhatsNew;
use std::sync::mpsc::Receiver;

const SETTING: &str = "update_show_whats_new";

#[derive(Default)]
pub struct UpdateNews {
    asked: bool,
    reading: Reading<Option<WhatsNew>>,
    waiting: Option<WhatsNew>,
    was_clear: bool,
    closing: Vec<Receiver<Result<String, String>>>,
}

impl UpdateNews {
    pub fn poll(&mut self, prw: &dyn Prw, said: &mut Said) {
        if !std::mem::replace(&mut self.asked, true) {
            self.reading
                .ask_as("Reading What's new", || prw.news_since_seen());
        }
        match self.reading.take() {
            Some(Ok(news)) => self.waiting = news,
            Some(Err(why)) => said.failed(Press::WhatsNew, why),
            None => {}
        }
        self.closing
            .retain(|kept| match Reading::recv(kept, "Closing What's new") {
                None => true,
                Some(Ok(_)) => false,
                Some(Err(why)) => {
                    said.failed(Press::WhatsNew, why);
                    false
                }
            });
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn take_when(&mut self, clear: bool) -> Option<WhatsNew> {
        let stays_clear = std::mem::replace(&mut self.was_clear, clear) && clear;
        stays_clear.then(|| self.waiting.take()).flatten()
    }

    pub fn closed(&mut self, never_again: bool, prw: &dyn Prw) {
        self.closing.push(prw.news_seen());
        if never_again {
            self.closing
                .push(prw.set_setting(SETTING.into(), "false".into()));
        }
    }
}
