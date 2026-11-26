use crate::busyask::BusyQuestion;
use crate::myprs::null_default;
use crate::reviews::Reviews;
use serde::Deserialize;
use std::collections::HashMap;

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

struct Refusal {
    stamp: Option<String>,
    words: String,
}

#[derive(Default)]
pub struct ReviewNow {
    refusals: HashMap<String, Refusal>,
}

impl ReviewNow {
    pub fn refuse(&mut self, key: &str, words: String) {
        let refusal = Refusal { stamp: None, words };
        self.refusals.insert(key.to_string(), refusal);
    }

    pub fn forget(&mut self, key: &str) {
        self.refusals.remove(key);
    }

    pub fn refused(&self, key: &str, stamp: &str) -> Option<&str> {
        let refusal = self.refusals.get(key)?;
        let same = refusal.stamp.as_deref().is_none_or(|kept| kept == stamp);
        same.then_some(refusal.words.as_str())
    }

    pub fn settle(&mut self, answer: &Reviews) {
        self.refusals.retain(|key, refusal| {
            answer.card_of(key).is_some_and(|card| {
                refusal.stamp.get_or_insert_with(|| card.stamp.clone()) == &card.stamp
            })
        });
    }
}
