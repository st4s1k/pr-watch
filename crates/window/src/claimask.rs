use crate::ask::Ask;
use crate::myprs::null_default;
use crate::prw::{CardAction, Prw, TicketPress};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ClaimQuestion {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
}

impl ClaimQuestion {
    pub fn parse(body: &str) -> Result<ClaimQuestion, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimTarget {
    pub key: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimRefused {
    pub key: String,
    pub why: String,
}

struct Reading {
    target: ClaimTarget,
    receiver: Receiver<Result<ClaimQuestion, String>>,
}

#[derive(Default)]
pub struct ClaimAskState {
    reading: Option<Reading>,
}

impl ClaimAskState {
    pub fn ask(&mut self, prw: &dyn Prw, target: ClaimTarget) {
        if self.reading.is_none() {
            let receiver = prw.claim_ask(target.key.clone());
            self.reading = Some(Reading { target, receiver });
        }
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn is_reading_for(&self, key: &str) -> bool {
        self.reading
            .as_ref()
            .is_some_and(|reading| reading.target.key == key)
    }

    pub fn poll(&mut self, asking: &mut Option<Ask>) -> Option<ClaimRefused> {
        let reading = self.reading.as_ref()?;
        let result = match reading.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Claim did not answer".into()),
        };
        let target = self.reading.take()?.target;
        match result {
            Err(why) => Some(ClaimRefused {
                key: target.key,
                why,
            }),
            Ok(question) => {
                let action = CardAction::Ticket {
                    key: target.key,
                    version: target.version,
                    press: TicketPress::Unclaim,
                };
                *asking = Some(Ask::new(&question.title, &question.sub, "Claim", action));
                None
            }
        }
    }
}
