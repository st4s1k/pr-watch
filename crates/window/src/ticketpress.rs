use crate::pending::{Control, Intent};
use prw_answers::tickets::TicketPress;

pub struct TicketPressUi;

impl TicketPressUi {
    pub fn control(press: &TicketPress) -> Control {
        let word = match press {
            TicketPress::Auto { .. } => return Control::TicketAuto,
            TicketPress::Choose {
                question, choice, ..
            } => return Control::Ticket(format!("choose:{question}:{choice}")),
            TicketPress::Stop => "stop",
            TicketPress::Start { .. } => "start",
            TicketPress::Unclaim => "unclaim",
            TicketPress::Mine => "mine",
            TicketPress::Unblock => "unblock",
            TicketPress::JiraMove { yes: true, .. } => "move",
            TicketPress::JiraMove { yes: false, .. } => "not-now",
            TicketPress::Build => "build",
            TicketPress::Answer { .. } => "answer",
            TicketPress::Steps { does, step } => {
                return Control::Ticket(match does.as_str() {
                    "done" => "steps-done".into(),
                    "give" => format!("step-give:{step}"),
                    _ => format!("step-tick:{step}"),
                })
            }
            TicketPress::QuestionDismiss { id } => {
                return Control::Ticket(format!("question-dismiss:{id}"));
            }
            TicketPress::Mark { .. } => "mark",
        };
        Control::Ticket(word.to_string())
    }

    pub fn intent(press: &TicketPress) -> Intent {
        let words = match press {
            TicketPress::Auto { on } => return Intent::On(*on),
            TicketPress::Answer { text } => return Intent::Picked(text.clone()),
            TicketPress::Stop => "Stopping\u{2026}",
            TicketPress::Start { full: Some(_) } | TicketPress::Mine => "Starting\u{2026}",
            TicketPress::Start { full: None } => "Resuming\u{2026}",
            TicketPress::Unclaim => "Claiming\u{2026}",
            TicketPress::Unblock => "Unblocking\u{2026}",
            TicketPress::JiraMove { yes: true, .. } => "Moving\u{2026}",
            TicketPress::Steps { does, .. } if does == "done" => "Moving\u{2026}",
            TicketPress::Build => "Building\u{2026}",
            TicketPress::JiraMove { yes: false, .. }
            | TicketPress::Choose { .. }
            | TicketPress::Steps { .. }
            | TicketPress::Mark { .. } => "Sending\u{2026}",
            TicketPress::QuestionDismiss { .. } => "Dismissing\u{2026}",
        };
        Intent::Words(words)
    }
}
