use crate::ask::Ask;
use crate::myprs::{null_default, FoldPress};
use crate::prw::{CardAction, Prw};
use crate::queuepane::QueueGo;
use crate::raise::Raise;
use crate::reading::Reading;
use crate::reviews::Held;
use prw_ui::theme::Tone;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueTone {
    Blue,
    Amber,
    #[default]
    #[serde(other)]
    Muted,
}

impl QueueTone {
    pub fn tone(self) -> Tone {
        match self {
            QueueTone::Blue => Tone::Blue,
            QueueTone::Amber => Tone::Amber,
            QueueTone::Muted => Tone::Muted,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueMark {
    #[default]
    Place,
    Running,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueOpens {
    Reviews,
    Mine,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Step {
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueWorkers {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
    #[serde(deserialize_with = "null_default")]
    pub n: u32,
    #[serde(deserialize_with = "null_default")]
    pub less: Step,
    #[serde(deserialize_with = "null_default")]
    pub more: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
}

impl Way {
    pub fn word(self) -> &'static str {
        match self {
            Way::Up => "up",
            Way::Down => "down",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Moves {
    #[serde(deserialize_with = "null_default")]
    pub up: bool,
    #[serde(deserialize_with = "null_default")]
    pub down: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueBar {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: QueueTone,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueRow {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: prw_types::PrNumber,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub mine: bool,
    #[serde(deserialize_with = "null_default")]
    pub stub: bool,
    #[serde(deserialize_with = "null_default")]
    pub mark: QueueMark,
    #[serde(deserialize_with = "null_default")]
    pub place: String,
    #[serde(deserialize_with = "null_default")]
    pub what: String,
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: QueueTone,
    #[serde(deserialize_with = "null_default")]
    pub next: Vec<String>,
    pub held: Option<Held>,
    #[serde(deserialize_with = "null_default")]
    pub presses: Vec<FoldPress>,
    pub opens: Option<QueueOpens>,
    #[serde(rename = "move")]
    pub moves: Option<Moves>,
}

impl QueueRow {
    pub fn label(&self) -> String {
        let said = [self.title.as_str(), self.what.as_str(), self.why.as_str()];
        let said = said.into_iter().chain(self.next.iter().map(String::as_str));
        said.filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueList {
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub workers: QueueWorkers,
    pub empty: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub bar: QueueBar,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<QueueRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueAnswer {
    #[serde(deserialize_with = "null_default")]
    pub queues: Vec<QueueList>,
    #[serde(deserialize_with = "null_default")]
    pub notes: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub placed: bool,
}

impl QueueAnswer {
    pub fn parse(body: &str) -> Result<QueueAnswer, serde_json::Error> {
        serde_json::from_str(body)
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
