use crate::chatstate::ChatUse;
use crate::rowactions::RowAction;
use eframe::egui::{Frame, Ui};
use prw_types::clock;
use prw_ui::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipQuestion {
    Fixed(&'static str),
    StandUp,
}

impl ChipQuestion {
    pub fn text(self) -> String {
        match self {
            Self::Fixed(text) => text.to_string(),
            Self::StandUp => format!(
                "Daily stand-up (short enough to say out loud in 30 seconds): only status changes since {} \u{2014} what moved or finished, what I am working on today, and any blockers with a one-line reason. Skip unchanged older items.",
                clock::last_workday(clock::now())
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub label: &'static str,
    pub question: ChipQuestion,
}

const GENERAL: [Chip; 5] = [
    Chip {
        label: "Stand-up",
        question: ChipQuestion::StandUp,
    },
    Chip {
        label: "What waits on whom",
        question: ChipQuestion::Fixed(
            "What waits on whom? List each open PR and ticket and who holds it.",
        ),
    },
    Chip {
        label: "Overnight",
        question: ChipQuestion::Fixed(
            "What did PR Watch do while I was away, and what failed or got stuck?",
        ),
    },
    Chip {
        label: "Sprint end",
        question: ChipQuestion::Fixed("What is open in the sprint, and what is at risk today?"),
    },
    Chip {
        label: "Jira vs reality",
        question: ChipQuestion::Fixed(
            "Which tickets have a Jira status that does not match their PR?",
        ),
    },
];

#[cfg(feature = "dev")]
const DEV: [Chip; 4] = [
    Chip {
        label: "Stand-up",
        question: ChipQuestion::Fixed(
            "Stand-up: what has been done, what is in progress, what is blocked or parked and why, and what is next?",
        ),
    },
    Chip {
        label: "Lanes status",
        question: ChipQuestion::Fixed("Which lanes are running or paused?"),
    },
    Chip {
        label: "Open topics",
        question: ChipQuestion::Fixed("What topics wait for me?"),
    },
    Chip {
        label: "Usage",
        question: ChipQuestion::Fixed("How much usage is left?"),
    },
];

const CARD: [Chip; 2] = [
    Chip {
        label: "Why is it stuck?",
        question: ChipQuestion::Fixed("Why is it stuck?"),
    },
    Chip {
        label: "What is next?",
        question: ChipQuestion::Fixed("What is next?"),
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
                        let question = chip.question.text();
                        if RowAction::chip(ui, chip.label)
                            .on_hover_text(&question)
                            .clicked()
                        {
                            said = Some(question);
                        }
                    }
                });
            });
        said
    }
}
