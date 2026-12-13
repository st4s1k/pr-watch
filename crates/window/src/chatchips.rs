use crate::chatstate::ChatUse;
use crate::rowactions::RowAction;
use eframe::egui::{Frame, Ui};
use prw_ui::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub label: &'static str,
    pub question: &'static str,
}

const GENERAL: [Chip; 5] = [
    Chip {
        label: "Stand-up",
        question: "Stand-up: what has been done, what is in progress, what is blocked and why, and what is next?",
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

#[cfg(feature = "dev")]
const DEV: [Chip; 4] = [
    Chip {
        label: "Stand-up",
        question: "Stand-up: what has been done, what is in progress, what is blocked or parked and why, and what is next?",
    },
    Chip {
        label: "Lanes status",
        question: "Which lanes are running or paused?",
    },
    Chip {
        label: "Open topics",
        question: "What topics wait for me?",
    },
    Chip {
        label: "Usage",
        question: "How much usage is left?",
    },
];

const CARD: [Chip; 2] = [
    Chip {
        label: "Why is it stuck?",
        question: "Why is it stuck?",
    },
    Chip {
        label: "What is next?",
        question: "What is next?",
    },
];

pub struct Chips;

impl Chips {
    pub fn of(using: Option<&ChatUse>) -> &'static [Chip] {
        #[cfg(feature = "dev")]
        if using.is_some_and(ChatUse::is_dev_chat) {
            return &DEV;
        }
        if using.is_some_and(ChatUse::is_card) {
            return &CARD;
        }
        &GENERAL
    }

    pub fn has_label(using: Option<&ChatUse>, label: &str) -> bool {
        Self::of(using)
            .iter()
            .any(|chip| chip.label.eq_ignore_ascii_case(label))
    }

    pub fn show(ui: &mut Ui, using: Option<&ChatUse>) -> Option<String> {
        let chips = Self::of(using);
        if chips.is_empty() {
            return None;
        }
        let mut said = None;
        Frame::new()
            .inner_margin(theme::PANE_TIGHT_PAD)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = theme::GAP;
                    for chip in chips {
                        if RowAction::chip(ui, chip.label).clicked() {
                            said = Some(chip.question.to_string());
                        }
                    }
                });
            });
        said
    }
}
