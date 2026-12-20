use crate::ask::Ask;
use crate::prw::{CardAction, Prw};
use crate::queuepane::QueueGo;
use crate::raise::Raise;
use crate::reading::Reading;
pub use prw_answers::queue::{
    Moves, QueueAnswer, QueueBar, QueueList, QueueMark, QueueOpens, QueueRow, QueueTone,
    QueueWorkers, Step, Way,
};
use prw_ui::theme::Tone;

pub trait QueueToneUi {
    fn tone(self) -> Tone;
}

impl QueueToneUi for QueueTone {
    fn tone(self) -> Tone {
        match self {
            QueueTone::Blue => Tone::Blue,
            QueueTone::Amber => Tone::Amber,
            QueueTone::Muted => Tone::Muted,
        }
    }
}

#[derive(Default)]
pub struct QueueState {
    pub raising: Option<Raise>,
    reading: Reading<QueueAnswer>,
    was_shown: bool,
}

impl QueueState {
    pub fn answer(&self) -> Option<&QueueAnswer> {
        self.reading.answer()
    }

    pub fn failed(&self) -> Option<&str> {
        self.reading.failed()
    }

    pub fn set_answer(&mut self, answer: Option<QueueAnswer>) {
        self.reading.set_answer(answer);
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_reading()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if !self.reading.is_reading() {
            self.reading
                .replace_as("Reading the Review queue", prw.queue());
        }
    }

    pub fn read_round(&mut self, prw: &dyn Prw) {
        self.ask(prw);
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.ask(prw);
        }
        self.was_shown = shown;
    }

    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.reading.mark_again();
        self.ask(prw);
    }

    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        self.reading.cancel();
        self.refresh(prw);
    }

    pub fn go(&mut self, go: QueueGo, prw: &dyn Prw) -> Option<QueueOut> {
        match go {
            QueueGo::Refresh => {
                self.refresh(prw);
                None
            }
            QueueGo::Open { key, opens } => Some(QueueOut::Open { key, opens }),
            QueueGo::Card(action) => Some(QueueOut::Card(action)),
            QueueGo::Copy(prompt) => Some(QueueOut::Copy(prompt)),
            QueueGo::Ask(ask) => Some(QueueOut::Ask(ask)),
        }
    }

    pub fn poll_pane(&mut self, prw: &dyn Prw, shown: bool) -> bool {
        self.opened(prw, shown);
        self.poll(prw)
    }

    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        let landed = self.reading.poll(|| prw.queue()).is_some();
        landed && !self.reading.is_reading()
    }
}

pub enum QueueOut {
    Open { key: String, opens: QueueOpens },
    Card(CardAction),
    Copy(String),
    Ask(Ask),
}
