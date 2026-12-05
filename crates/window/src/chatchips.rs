use crate::chat::Thread;
use crate::rowactions::RowAction;
use eframe::egui::Ui;
use prw_ui::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub label: &'static str,
    pub question: &'static str,
}

const CARD: [Chip; 1] = [Chip {
    label: "Why is it stuck?",
    question: "Why is it stuck?",
}];

const CLEAN: [Chip; 5] = [
    Chip {
        label: "Stand-up",
        question: "Stand-up: what did I do yesterday, what is today, what is next, and what should I ask for?",
    },
    Chip {
        label: "What waits on whom",
        question: "What waits on whom? List each open PR and ticket and who holds it.",
    },
    Chip {
        label: "Overnight",
        question: "What did PR Watch do while I was away, and what failed or got stuck?",
    },
    Chip {
        label: "Sprint end",
        question: "What is open in the sprint, and what is at risk today?",
    },
    Chip {
        label: "Jira vs reality",
        question: "Which tickets have a Jira status that does not match their PR?",
    },
];

pub struct Chips;

impl Chips {
    pub fn of(thread: &Thread, card: bool) -> &'static [Chip] {
        let talked = thread
            .messages
            .iter()
            .any(|message| message.who == "you" || message.who == "session");
        if talked {
            &[]
        } else if card {
            &CARD
        } else {
            &CLEAN
        }
    }

    pub fn show(ui: &mut Ui, thread: &Thread, card: bool) -> Option<String> {
        let chips = Self::of(thread, card);
        if chips.is_empty() {
            return None;
        }
        let mut said = None;
        ui.add_space(theme::SMALL_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            for chip in chips {
                if RowAction::chip(ui, chip.label).clicked() {
                    said = Some(chip.question.to_string());
                }
            }
        });
        said
    }
}
