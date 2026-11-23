// The presses of the Review queue that are no row's Pause, Resume or Stop: Move up and Move down and Reset to automatic order
// (`POST /api/action queue-order`), and the workers' - and + (`POST /api/action at-once`). A raise asks first: `prw` answers
// the first press with the question (what a worker costs), and a yes sends it again with `ack`. The window keeps the presses
// in flight, the question and the words a refusal left; `prw` works out the order, the numbers and the words.
use crate::myprs::null_default;
use crate::prw::{Prw, Told};
use crate::queue::Reorder;
use crate::toolfeed::Presses;
use serde::Deserialize;
use serde_json::json;

/// What a worker cost on this Mac: the reviews it counts them in, and the megabytes each used and how many it averaged over,
/// none while too few ran.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cost {
    #[serde(deserialize_with = "null_default")]
    pub reviews: String,
    pub mb: Option<u32>,
    pub of: Option<u32>,
}

/// The question before a raise, as `prw` words it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Raise {
    #[serde(deserialize_with = "null_default")]
    pub title: String,
    #[serde(deserialize_with = "null_default")]
    pub sub: String,
    /// The queue it is for (`prs` or `mine`) and the number it asks for.
    #[serde(deserialize_with = "null_default")]
    pub queue: String,
    #[serde(deserialize_with = "null_default")]
    pub n: u32,
    /// The words of the yes: "Add a worker".
    #[serde(deserialize_with = "null_default")]
    pub yes: String,
    #[serde(deserialize_with = "null_default")]
    pub costs: Vec<Cost>,
    /// How few reviews are too few to average.
    #[serde(deserialize_with = "null_default")]
    pub least: u32,
    /// Past `past` workers the question comes every time.
    #[serde(deserialize_with = "null_default")]
    pub always: bool,
    #[serde(deserialize_with = "null_default")]
    pub past: u32,
}

/// The press key of the order, and of a queue's workers.
const ORDER: &str = "order";

fn workers_key(queue: &str) -> String {
    format!("workers {queue}")
}

/// The queue's presses in flight, the question a raise asks and what the last refusal said.
#[derive(Default)]
pub struct QueuePress {
    presses: Presses,
    /// The question a raise asks, until it is answered.
    pub raising: Option<Raise>,
    /// Why the last press was refused, until the next press.
    pub refused: Option<String>,
}

impl QueuePress {
    /// Your own order, as a move left it.
    pub fn order(&mut self, reorder: Reorder, prw: &dyn Prw) {
        let body = json!({"action": "queue-order", "order": reorder.order, "moved": reorder.moved});
        self.refused = None;
        self.presses
            .send(ORDER, || prw.tool_post("/api/action".into(), body));
    }

    /// Reset to automatic order: the queue goes by its own rules again.
    pub fn reset(&mut self, prw: &dyn Prw) {
        let body = json!({"action": "queue-order", "reset": true});
        self.refused = None;
        self.presses
            .send(ORDER, || prw.tool_post("/api/action".into(), body));
    }

    /// The workers' - or + of `queue`: `n` is the number it asks for. A raise is answered with its question.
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

    /// The yes of the raise's question: the same press again, with `ack`.
    pub fn raise_yes(&mut self, prw: &dyn Prw) {
        if let Some(ask) = self.raising.take() {
            self.workers(&ask.queue, ask.n, true, prw);
        }
    }

    /// Cancel, Escape or a click outside: nothing changes.
    pub fn raise_no(&mut self) {
        self.raising = None;
    }

    /// Whether the queue's workers are being set: their buttons wait.
    pub fn is_setting(&self, queue: &str) -> bool {
        self.presses.is_flying(&workers_key(queue))
    }

    pub fn is_busy(&self) -> bool {
        self.presses.is_busy()
    }

    /// Takes the answers that came; whether one of them changed the queue (the pane reads it again).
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

    /// The question a raise asked, when the answer is one.
    fn asks(told: &Told) -> Option<Raise> {
        serde_json::from_value(told.body["ask"].clone())
            .ok()
            .filter(|ask: &Raise| !ask.queue.is_empty())
    }
}
