use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses};
use serde::Deserialize;
use std::sync::Arc;

pub const PHONE_EVERY: f64 = 5.0;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PhoneLine {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    #[serde(deserialize_with = "null_default")]
    pub level: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PhoneAnswer {
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub network: String,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<PhoneLine>,
    #[serde(deserialize_with = "null_default")]
    pub qr: String,
}

#[derive(Default)]
pub struct PhoneState {
    pub feed: Feed<PhoneAnswer>,
    pub presses: Presses,
    read_at: Option<f64>,
}

const SWITCH: &str = "switch";

impl PhoneState {
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read("/api/phone".into()));
    }

    pub fn switch(&mut self, on: bool, prw: &dyn Prw) {
        self.presses.send(SWITCH, || {
            prw.tool_post("/api/phone".into(), serde_json::json!({"on": on}))
        });
    }

    pub fn refused(&self) -> Option<&str> {
        self.presses
            .said(SWITCH)
            .filter(|said| !said.ok)
            .map(|said| said.words.as_str())
    }

    pub fn is_switching(&self) -> bool {
        self.presses.is_flying(SWITCH)
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, showing: bool) {
        if self.feed.poll(|| prw.tool_read("/api/phone".into())) {
            self.read_at = Some(now);
        }
        for (key, told) in self.presses.poll() {
            if key == SWITCH {
                let phone = told.body["phone"].clone();
                match serde_json::from_value::<PhoneAnswer>(phone) {
                    Ok(answer) if told.ok => self.feed.answer = Some(Arc::new(answer)),
                    _ => self.feed.reread(|| prw.tool_read("/api/phone".into())),
                }
                self.read_at = Some(now);
            }
        }
        let on = self.feed.answer.as_ref().is_some_and(|phone| phone.on);
        let due = self.read_at.is_none_or(|at| now - at >= PHONE_EVERY);
        if showing && on && self.refused().is_none() && due && !self.feed.is_busy() {
            self.read_at = Some(now);
            self.feed.reread(|| prw.tool_read("/api/phone".into()));
        }
    }

    pub fn next_read(&self, now: f64, showing: bool) -> Option<f64> {
        let on = self.feed.answer.as_ref().is_some_and(|phone| phone.on);
        (showing && on && self.refused().is_none() && !self.feed.is_busy())
            .then(|| (PHONE_EVERY - self.read_at.map_or(PHONE_EVERY, |at| now - at)).max(0.0))
    }
}
