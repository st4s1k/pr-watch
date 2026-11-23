// Review now and Go first on a PR reviews card: the press in flight (the card says "Queuing…" until `prw` answers), what `prw`
// answered (its words, and the question when every worker is busy) and why it did not start the review. A refusal is `prw`'s
// own line, kept on the card for as long as the card is what it was when `prw` refused (its `stamp`, taken from the first
// answer of PR reviews that was read after the refusal: a push, a pass or a new limit changes it, and the refusal goes). The
// window words nothing itself.
use crate::busyask::BusyQuestion;
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::reviews::Reviews;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What `prw` answers a Review now that it took: its words, and the question when every worker of the queue is busy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Pressed {
    #[serde(deserialize_with = "null_default")]
    pub message: String,
    pub busy: Option<BusyQuestion>,
}

impl Pressed {
    pub fn parse(body: &str) -> Result<Pressed, serde_json::Error> {
        serde_json::from_str(body)
    }
}

/// What a finished press gives back for the window to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Polled {
    /// `prw` queued it: its words for the status bar.
    Done(String),
    /// `prw` queued it at the front and asks how, as every worker is busy.
    Busy(Box<BusyQuestion>),
    /// `prw` did not start it: its line stays on the card.
    Refused,
}

/// A press that waits for `prw`.
struct InFlight {
    key: String,
    answer: Receiver<Result<Pressed, String>>,
}

/// Why `prw` did not start a review, for the card that has this stamp.
struct Refusal {
    /// The card's stamp as `prw` left it after the refusal; none until the first answer read after it comes.
    stamp: Option<String>,
    words: String,
}

/// The Review now presses of the PR reviews pane.
#[derive(Default)]
pub struct ReviewNow {
    in_flight: Vec<InFlight>,
    refusals: HashMap<String, Refusal>,
}

impl ReviewNow {
    /// Presses Review now on the PR `repo` #`number` (its card's `key`). A press of the same card while one is in flight is
    /// not sent. A new press drops the line of the last refusal.
    pub fn send(&mut self, prw: &dyn Prw, key: &str, repo: &str, number: u32) {
        if self.is_queuing(key) {
            return;
        }
        self.refusals.remove(key);
        self.in_flight.push(InFlight {
            key: key.to_string(),
            answer: prw.review_now(repo.to_string(), number),
        });
    }

    /// Whether the press on the card of `key` waits for `prw`: the card says "Queuing…".
    pub fn is_queuing(&self, key: &str) -> bool {
        self.in_flight.iter().any(|press| press.key == key)
    }

    /// Whether any press waits for `prw`.
    pub fn is_pressing(&self) -> bool {
        !self.in_flight.is_empty()
    }

    /// Why `prw` did not start the review of `key`, while its card still has this `stamp` (or none is known yet).
    pub fn refused(&self, key: &str, stamp: &str) -> Option<&str> {
        let refusal = self.refusals.get(key)?;
        let same = refusal.stamp.as_deref().is_none_or(|kept| kept == stamp);
        same.then_some(refusal.words.as_str())
    }

    /// Takes the answers that have come. A refusal is kept for its card.
    pub fn poll(&mut self) -> Vec<Polled> {
        let mut done = Vec::new();
        for press in std::mem::take(&mut self.in_flight) {
            let result = match press.answer.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => {
                    self.in_flight.push(press);
                    continue;
                }
                Err(TryRecvError::Disconnected) => {
                    Err("Review now ended without an answer".to_string())
                }
            };
            match result {
                Ok(Pressed {
                    busy: Some(question),
                    ..
                }) => done.push(Polled::Busy(Box::new(question))),
                Ok(Pressed { message, .. }) => done.push(Polled::Done(message)),
                Err(words) => {
                    let refusal = Refusal { stamp: None, words };
                    self.refusals.insert(press.key, refusal);
                    done.push(Polled::Refused);
                }
            }
        }
        done
    }

    /// Takes a new answer of PR reviews, which was read after every refusal it meets: a refusal that waits for its card's
    /// stamp takes the one in the answer (the card as `prw` left it), and a refusal of a card that is no longer what it was,
    /// or is gone, is forgotten.
    pub fn settle(&mut self, answer: &Reviews) {
        self.refusals.retain(|key, refusal| {
            answer.card_of(key).is_some_and(|card| {
                refusal.stamp.get_or_insert_with(|| card.stamp.clone()) == &card.stamp
            })
        });
    }
}
