use crate::chat::Thread;
use crate::rowactions::RowAction;
use eframe::egui::Ui;
use prw_ui::theme;

type Chip = (&'static str, &'static str);

const CARD: [Chip; 1] = [("Why is it stuck?", "Why is it stuck?")];

const CLEAN: [Chip; 5] = [
    (
        "Stand-up",
        "Stand-up: what did I do yesterday, what is today, what is next, and what should I ask for?",
    ),
    (
        "What waits on whom",
        "What waits on whom? List each open PR and ticket and who holds it.",
    ),
    (
        "Overnight",
        "What did PR Watch do while I was away, and what failed or got stuck?",
    ),
    (
        "Sprint end",
        "What is open in the sprint, and what is at risk today?",
    ),
    (
        "Jira vs reality",
        "Which tickets have a Jira status that does not match their PR?",
    ),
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
            for (label, question) in chips {
                if RowAction::chip(ui, label).clicked() {
                    said = Some((*question).to_string());
                }
            }
        });
        said
    }
}
