// Settings › Phone: "Open on your phone", the switch (it acts at once), the address with Copy and its QR code, and what blocks
// it. `prw serve` owns the phone listener: `GET /api/phone` says how it stands and `POST /api/phone` switches it. While it is on
// and nothing blocks it, the state reads again every few seconds, as the page's did.
use crate::myprs::null_default;
use crate::prw::Prw;
use crate::toolfeed::{Feed, Presses};
use serde::Deserialize;

/// How often the state reads while the phone is on, in seconds.
pub const PHONE_EVERY: f64 = 5.0;

/// One line the listener says: what it listens on, or why it waits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PhoneLine {
    #[serde(deserialize_with = "null_default")]
    pub text: String,
    /// `info`, `warn` or `bad`.
    #[serde(deserialize_with = "null_default")]
    pub level: String,
}

/// `GET /api/phone`: how the phone stands.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PhoneAnswer {
    #[serde(deserialize_with = "null_default")]
    pub on: bool,
    #[serde(deserialize_with = "null_default")]
    pub status: String,
    /// The address to open on the phone, empty while nothing listens.
    #[serde(deserialize_with = "null_default")]
    pub url: String,
    #[serde(deserialize_with = "null_default")]
    pub network: String,
    #[serde(deserialize_with = "null_default")]
    pub lines: Vec<PhoneLine>,
    /// The address as a QR code, an SVG.
    #[serde(deserialize_with = "null_default")]
    pub qr: String,
}

/// What the window keeps of the phone: the last answer, the switch in flight and why the last press was refused.
#[derive(Default)]
pub struct PhoneState {
    pub feed: Feed<PhoneAnswer>,
    pub presses: Presses,
    read_at: Option<f64>,
}

const SWITCH: &str = "switch";

impl PhoneState {
    /// Reads when the section first shows.
    pub fn ensure(&mut self, prw: &dyn Prw) {
        self.feed.ensure(|| prw.tool_read("/api/phone".into()));
    }

    /// Switches the phone on or off at once; `prw` says why it could not.
    pub fn switch(&mut self, on: bool, prw: &dyn Prw) {
        self.presses.send(SWITCH, || {
            prw.tool_post("/api/phone".into(), serde_json::json!({"on": on}))
        });
    }

    /// Why the last switch was refused.
    pub fn refused(&self) -> Option<&str> {
        self.presses
            .said(SWITCH)
            .filter(|said| !said.ok)
            .map(|said| said.words.as_str())
    }

    pub fn is_switching(&self) -> bool {
        self.presses.is_flying(SWITCH)
    }

    pub fn is_busy(&self) -> bool {
        self.feed.is_busy() || self.presses.is_busy()
    }

    /// Takes the answers that came; reads again every few seconds while the phone is on and nothing refused it.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64, showing: bool) {
        if self.feed.poll(|| prw.tool_read("/api/phone".into())) {
            self.read_at = Some(now);
        }
        for (key, told) in self.presses.poll() {
            if key == SWITCH {
                let phone = told.body["phone"].clone();
                match serde_json::from_value::<PhoneAnswer>(phone) {
                    Ok(answer) if told.ok => self.feed.answer = Some(answer),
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

    /// Seconds until the next read, while the phone shows on.
    pub fn next_read(&self, now: f64) -> Option<f64> {
        let on = self.feed.answer.as_ref().is_some_and(|phone| phone.on);
        on.then(|| (PHONE_EVERY - self.read_at.map_or(PHONE_EVERY, |at| now - at)).max(0.0))
    }
}
