use crate::pending::{Control, Intent, Pending};
use crate::queue::Reorder;
use serde_json::{json, Value};

pub const ORDER: &str = "order";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueuePress {
    Order { key: String, reorder: Reorder },
    Reset,
    Workers { queue: String, n: u32, ack: bool },
}

impl QueuePress {
    pub fn keys(&self) -> Vec<(Control, String)> {
        let at =
            |control: &str, target: &str| (Control::Queue(control.to_string()), target.to_string());
        match self {
            QueuePress::Order { key, .. } => vec![at(ORDER, ORDER), at("move", key)],
            QueuePress::Reset => vec![at(ORDER, ORDER), at("reset", ORDER)],
            QueuePress::Workers { queue, .. } => vec![at("workers", queue)],
        }
    }

    pub fn intent(&self) -> Intent {
        match self {
            QueuePress::Order { .. } => Intent::Words("Moving\u{2026}"),
            QueuePress::Reset => Intent::Words("Resetting\u{2026}"),
            QueuePress::Workers { n, .. } => Intent::Picked(n.to_string()),
        }
    }

    pub fn wire(&self) -> (&'static str, Value) {
        let body = match self {
            QueuePress::Order { reorder, .. } => {
                json!({"action": "queue-order", "order": reorder.order, "moved": reorder.moved})
            }
            QueuePress::Reset => json!({"action": "queue-order", "reset": true}),
            QueuePress::Workers { queue, n, ack } => {
                let mut body = json!({"action": "at-once", "queue": queue, "n": n});
                if *ack {
                    body["ack"] = json!(true);
                }
                body
            }
        };
        ("/api/action", body)
    }

    pub fn ordering(pending: &Pending) -> bool {
        pending
            .intent(&Control::Queue(ORDER.into()), ORDER)
            .is_some()
    }
}
