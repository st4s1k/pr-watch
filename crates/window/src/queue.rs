// The Review queue pane's data: the wire types of `GET /api/queue` (the two queues, PR reviews and My PRs, each with the
// workers it has, its item for the status bar and its rows: the reviews that run, then the PRs that wait) and the state that
// reads them. `prw` words every row (what it is, why it waits, the presses it offers) and the notes under the list; the
// window works out nothing.
use crate::myprs::{null_default, FoldPress};
use crate::prw::Prw;
use crate::queuepress::QueuePress;
use crate::reviews::Held;
use prw_ui::theme::Tone;
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The tone `prw` gives a row's words or a status bar item: blue while a review runs, amber on a paused row, else muted.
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

/// What stands in a row's mark: its place in line, a spinner while its review runs, two bars while a Pause holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueMark {
    #[default]
    Place,
    Running,
    Paused,
}

/// Where a click on a row shows its card: in PR reviews, or in Detail for a PR of yours. A pass `prw` names with no card
/// opens nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueOpens {
    Reviews,
    Mine,
}

/// One end of the workers' stepper: whether it can go that way and what its hover says (why not, when it cannot).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Step {
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub tip: String,
}

/// A queue's workers as `prw` words them: "2 workers · 1 busy" and the hover text, the number there are now and the stepper's
/// two ends.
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

/// Your own order of the queue as one move leaves it: the keys of both queues, first to last, and the key the move puts
/// first, which is asked for as Go first is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Reorder {
    #[serde(deserialize_with = "null_default")]
    pub order: Vec<String>,
    pub moved: Option<String>,
}

/// The two moves of a waiting row: none at an end of its queue.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Moves {
    pub up: Option<Reorder>,
    pub down: Option<Reorder>,
}

/// A queue's item of the status bar: "PR reviews: 2 running, 1 worker" in its tone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueBar {
    #[serde(deserialize_with = "null_default")]
    pub words: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: QueueTone,
}

/// One row of a queue: a review that runs or a PR that waits for one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueRow {
    /// "web#77", the PR as the cards name it.
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub repo: String,
    #[serde(deserialize_with = "null_default")]
    pub number: u32,
    /// A review of one of your own PRs.
    #[serde(deserialize_with = "null_default")]
    pub mine: bool,
    /// A pass `prw` names with no card: its row opens nothing and has no presses.
    #[serde(deserialize_with = "null_default")]
    pub stub: bool,
    #[serde(deserialize_with = "null_default")]
    pub mark: QueueMark,
    /// The place in line, "–" for one with no place of the server's while the queue is in your order.
    #[serde(deserialize_with = "null_default")]
    pub place: String,
    /// "web #78 · 120 lines".
    #[serde(deserialize_with = "null_default")]
    pub what: String,
    /// What it does or waits for.
    #[serde(deserialize_with = "null_default")]
    pub why: String,
    #[serde(deserialize_with = "null_default")]
    pub tone: QueueTone,
    /// The later jobs of the same PR, a line each.
    #[serde(deserialize_with = "null_default")]
    pub next: Vec<String>,
    /// Copy as prompt and Open in my session, for a pass a limit holds.
    pub held: Option<Held>,
    /// Pause or Resume and Stop, on a review that runs.
    #[serde(deserialize_with = "null_default")]
    pub presses: Vec<FoldPress>,
    pub opens: Option<QueueOpens>,
    /// Move up and Move down, on a PR that waits for a review of its own.
    #[serde(rename = "move")]
    pub moves: Option<Moves>,
}

impl QueueRow {
    /// What a screen reader says of the row: the PR, what it does or waits for, and the later jobs of the same PR.
    pub fn label(&self) -> String {
        let said = [self.what.as_str(), self.why.as_str()];
        let said = said.into_iter().chain(self.next.iter().map(String::as_str));
        said.filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// One of the two queues.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueList {
    /// `prs` or `mine`.
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub workers: QueueWorkers,
    /// What a queue with no row says.
    pub empty: Option<String>,
    #[serde(deserialize_with = "null_default")]
    pub bar: QueueBar,
    #[serde(deserialize_with = "null_default")]
    pub rows: Vec<QueueRow>,
}

/// The whole `GET /api/queue` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QueueAnswer {
    #[serde(deserialize_with = "null_default")]
    pub queues: Vec<QueueList>,
    /// Why nothing starts and how many passes ran today, under the list.
    #[serde(deserialize_with = "null_default")]
    pub notes: Vec<String>,
    /// You ordered a queue: Reset to automatic order has something to give up.
    #[serde(deserialize_with = "null_default")]
    pub placed: bool,
}

impl QueueAnswer {
    pub fn parse(body: &str) -> Result<QueueAnswer, serde_json::Error> {
        serde_json::from_str(body)
    }
}

type Reading = Receiver<Result<QueueAnswer, String>>;

/// What the window keeps of the Review queue: the last answer, why a read failed and the one read in flight. Nothing here is
/// saved. The status bar reads the same answer, so the round that reads My PRs reads the queue with it.
#[derive(Default)]
pub struct QueueState {
    pub answer: Option<QueueAnswer>,
    pub failed: Option<String>,
    /// Your order, the workers and the question a raise asks.
    pub press: QueuePress,
    reading: Option<Reading>,
    /// A read asked for while another ran: it goes out when that one is in.
    again: bool,
    /// The pane was on screen at the last look.
    was_shown: bool,
}

impl QueueState {
    /// Whether a read or a press is in flight.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || self.press.is_busy()
    }

    fn ask(&mut self, prw: &dyn Prw) {
        if self.reading.is_none() {
            self.again = false;
            self.reading = Some(prw.queue());
        }
    }

    /// The round that reads My PRs reads the queue with it. Nothing while a read runs.
    pub fn read_round(&mut self, prw: &dyn Prw) {
        self.ask(prw);
    }

    /// Reads once as the pane comes on screen, and not again while it stays.
    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if shown && !self.was_shown {
            self.ask(prw);
        }
        self.was_shown = shown;
    }

    /// The refresh icon: reads again. While a read runs, it reads once that one is in.
    pub fn refresh(&mut self, prw: &dyn Prw) {
        self.again = true;
        self.ask(prw);
    }

    /// A press of a row (Pause, Resume, Stop) was answered: reads again, for what it changed. A read in flight left before
    /// `prw` answered, so its answer is let go.
    pub fn read_after_press(&mut self, prw: &dyn Prw) {
        self.reading = None;
        self.refresh(prw);
    }

    /// Takes the answer that has come. A failed read keeps the last rows.
    pub fn poll(&mut self, prw: &dyn Prw) {
        if self.press.poll() {
            self.read_after_press(prw);
        }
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
    }
}
