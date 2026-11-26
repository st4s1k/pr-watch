use crate::busyask::BusyQuestion;
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::reviews::Reviews;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Polled {
    Done(String),
    Busy(Box<BusyQuestion>),
    Refused,
}

struct InFlight {
    key: String,
    answer: Receiver<Result<Pressed, String>>,
}

struct Refusal {
    stamp: Option<String>,
    words: String,
}

#[derive(Default)]
pub struct ReviewNow {
    in_flight: Vec<InFlight>,
    refusals: HashMap<String, Refusal>,
}

impl ReviewNow {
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

    pub fn is_queuing(&self, key: &str) -> bool {
        self.in_flight.iter().any(|press| press.key == key)
    }

    pub fn refused(&self, key: &str, stamp: &str) -> Option<&str> {
        let refusal = self.refusals.get(key)?;
        let same = refusal.stamp.as_deref().is_none_or(|kept| kept == stamp);
        same.then_some(refusal.words.as_str())
    }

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

    pub fn settle(&mut self, answer: &Reviews) {
        self.refusals.retain(|key, refusal| {
            answer.card_of(key).is_some_and(|card| {
                refusal.stamp.get_or_insert_with(|| card.stamp.clone()) == &card.stamp
            })
        });
    }
}
