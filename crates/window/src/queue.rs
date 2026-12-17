use crate::myprs::{null_default, FoldPress};
use crate::prw::Prw;
use crate::raise::Raise;
use crate::reviews::Held;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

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
        let said = [self.what.as_str(), self.why.as_str()];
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

type Reading = Receiver<Result<QueueAnswer, String>>;

#[derive(Default)]
pub struct QueueState {
    pub answer: Option<QueueAnswer>,
    pub failed: Option<String>,
    pub raising: Option<Raise>,
    reading: Option<Reading>,
    again: bool,
    was_shown: bool,
}

impl QueueState {
    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.queue());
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
        self.again = true;
        self.ask(prw);
    }

    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        self.reading = None;
        self.refresh(prw);
    }

    pub fn poll(&mut self, prw: &dyn Prw) -> bool {
        let mut landed = false;
        if let Some(receiver) = &self.reading {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(
                    "Reading the Review queue ended without an answer".into(),
                )),
            };
            if let Some(result) = result {
                self.reading = None;
                match result {
                    Ok(answer) => {
                        landed = true;
                        self.failed = None;
                        self.answer = Some(answer);
                    }
                    Err(why) => self.failed = Some(why),
                }
            }
        }
        if self.again {
            self.ask(prw);
        }
        landed && self.reading.is_none()
    }
}
