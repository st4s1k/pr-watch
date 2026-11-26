use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::queue::Reorder;
use crate::toolfeed::Presses;
use serde::Deserialize;
use serde_json::json;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cost {
    #[serde(deserialize_with = "null_default")]
    pub reviews: String,
    pub mb: Option<u32>,
    pub of: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Raise {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
    #[serde(deserialize_with = "null_default")]
    pub queue: String,
    #[serde(deserialize_with = "null_default")]
    pub n: u32,
    #[serde(deserialize_with = "null_default")]
    pub yes: String,
    #[serde(deserialize_with = "null_default")]
    pub costs: Vec<Cost>,
    #[serde(deserialize_with = "null_default")]
    pub least: u32,
    #[serde(deserialize_with = "null_default")]
    pub always: bool,
    #[serde(deserialize_with = "null_default")]
    pub past: u32,
}

const ORDER: &str = "order";

fn workers_key(queue: &str) -> String {
    format!("workers {queue}")
}

#[derive(Default)]
pub struct QueuePress {
    presses: Presses,
    pub raising: Option<Raise>,
    pub refused: Option<String>,
}

impl QueuePress {
    pub fn order(&mut self, reorder: Reorder, prw: &dyn Prw) {
        let body = json!({"action": "queue-order", "order": reorder.order, "moved": reorder.moved});
        self.refused = None;
        self.presses
            .send(ORDER, || prw.tool_post("/api/action".into(), body));
    }

    pub fn reset(&mut self, prw: &dyn Prw) {
        let body = json!({"action": "queue-order", "reset": true});
        self.refused = None;
        self.presses
            .send(ORDER, || prw.tool_post("/api/action".into(), body));
    }

    pub fn workers(&mut self, queue: &str, n: u32, ack: bool, prw: &dyn Prw) {
        let mut body = json!({"action": "at-once", "queue": queue, "n": n});
        if ack {
            body["ack"] = json!(true);
        }
        self.refused = None;
        self.presses.send(&workers_key(queue), || {
            prw.tool_post("/api/action".into(), body)
        });
    }

    pub fn raise_yes(&mut self, prw: &dyn Prw) {
        if let Some(ask) = self.raising.take() {
            self.workers(&ask.queue, ask.n, true, prw);
        }
    }

    pub fn raise_no(&mut self) {
        self.raising = None;
    }

    pub fn is_setting(&self, queue: &str) -> bool {
        self.presses.is_flying(&workers_key(queue))
    }

    pub fn is_busy(&self) -> bool {
        self.presses.is_busy()
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for (key, told) in self.presses.poll() {
            match Self::asks(&told) {
                Some(ask) if key != ORDER => self.raising = Some(ask),
                _ if told.ok => changed = true,
                _ => {
                    self.refused = Some(told.message());
                    changed = true;
                }
            }
        }
        changed
    }

    fn asks(told: &Told) -> Option<Raise> {
        serde_json::from_value(told.body["ask"].clone())
            .ok()
            .filter(|ask: &Raise| !ask.queue.is_empty())
    }
}
