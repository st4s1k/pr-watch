use crate::pending::{Control, Intent, Pending};
pub use prw_answers::queue::{QueuePress, Way};

pub const ORDER: &str = "order";

pub fn ordering(pending: &Pending) -> bool {
    pending
        .intent(&Control::Queue(ORDER.into()), ORDER)
        .is_some()
}

pub trait QueuePressUi {
    fn keys(&self) -> Vec<(Control, String)>;
    fn intent(&self) -> Intent;
}

impl QueuePressUi for QueuePress {
    fn keys(&self) -> Vec<(Control, String)> {
        let at =
            |control: &str, target: &str| (Control::Queue(control.to_string()), target.to_string());
        match self {
            QueuePress::Order { key, .. } => vec![at(ORDER, ORDER), at("move", key)],
            QueuePress::Reset => vec![at(ORDER, ORDER), at("reset", ORDER)],
            QueuePress::Workers { queue, .. } => vec![at("workers", queue)],
        }
    }

    fn intent(&self) -> Intent {
        match self {
            QueuePress::Order { .. } => Intent::Words("Moving\u{2026}"),
            QueuePress::Reset => Intent::Words("Resetting\u{2026}"),
            QueuePress::Workers { n, .. } => Intent::Picked(n.to_string()),
        }
    }
}
