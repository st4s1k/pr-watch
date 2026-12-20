use crate::pending::{Control, Intent};
pub use prw_answers::actions::MinePress;

pub fn wait_set_control(ticket: &str) -> Control {
    Control::Word(format!("wait-set:{ticket}"))
}

pub trait MinePressUi {
    fn control(&self) -> Control;
    fn intent(&self) -> Option<Intent>;
}

impl MinePressUi for MinePress {
    fn control(&self) -> Control {
        let word = Control::Word;
        match self {
            MinePress::Rebase { .. } => Control::Rebase,
            MinePress::Mark { id, .. } | MinePress::ChangeDone { id } => word(format!("mark:{id}")),
            MinePress::TeamMark { id, .. } => word(format!("team-mark:{id}")),
            MinePress::Tell { how, .. } => word(format!("tell:{how}")),
            MinePress::Send { id: Some(id) } => word(format!("send:{id}")),
            MinePress::Send { id: None } => word("send-all".to_string()),
            MinePress::Rerun { check } => word(format!("rerun:{check}")),
            MinePress::TeamPost { id } => word(format!("team-post:{id}")),
            MinePress::WaitSet { ticket, .. } => wait_set_control(ticket),
            MinePress::WaitClear { ticket } => word(format!("wait-clear:{ticket}")),
            MinePress::AfterClear => word("after-clear".to_string()),
            MinePress::Reviewers { .. } => word("reviewers".to_string()),
            MinePress::ConditionMet { n } => word(format!("condition-met:{n}")),
        }
    }

    fn intent(&self) -> Option<Intent> {
        let words = match self {
            MinePress::Mark { mark, .. } | MinePress::TeamMark { mark, .. } => {
                return Some(Intent::Picked(mark.clone()))
            }
            MinePress::ChangeDone { .. } | MinePress::ConditionMet { .. } => "Marking\u{2026}",
            MinePress::Rebase { .. } => "Rebasing\u{2026}",
            MinePress::Send { .. } => "Sending\u{2026}",
            MinePress::Tell { how, .. } => match how.as_str() {
                "start" => "Starting\u{2026}",
                "stop" => "Stopping\u{2026}",
                "again" => "Telling\u{2026}",
                "keep" => "Keeping\u{2026}",
                "throw" => "Setting aside\u{2026}",
                _ => "Sending\u{2026}",
            },
            MinePress::Rerun { .. } => "Re-running\u{2026}",
            MinePress::TeamPost { .. } => "Posting\u{2026}",
            MinePress::WaitSet { .. } => "Setting the wait\u{2026}",
            MinePress::WaitClear { .. } | MinePress::AfterClear => "Clearing\u{2026}",
            MinePress::Reviewers { add, .. } if add.is_empty() => "Taking off\u{2026}",
            MinePress::Reviewers { .. } => "Asking\u{2026}",
        };
        Some(Intent::Words(words))
    }
}
