// Start on a ticket asks how far PR Watch goes, in a dialog over the window: "Start KEY · title", two choices and Cancel and
// Start. "Build it, then I decide": the session plans, builds and opens the PR, and its findings wait for you in My PRs.
// "Fully automatic": the same, and its PRs get Auto-fix and Auto-push from their first push. It opens on the choice `prw`
// gives (`Tickets::start_full`); Escape, a click outside and Cancel start nothing. Start gives the press to send.
use crate::prw::{CardAction, TicketPress};
use eframe::egui::{self, Align, Context, Id, Layout, Modal, RichText, Ui};
use prw_ui::question;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;

/// The two choices: whether PR Watch goes the whole way, the name and the line that says what it means.
const CHOICES: [(bool, &str, &str); 2] = [
    (
        false,
        "Build it, then I decide",
        "Plan, build, tests and the PR. Its PRs wait for you: you read the findings and turn Auto-fix on in My PRs.",
    ),
    (
        true,
        "Fully automatic",
        "The same, and its PRs get Auto-fix and Auto-push from their first push: findings, comments, conflicts and pushes with nobody pressing anything.",
    ),
];

/// What the person answered this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Start,
    Cancel,
}

/// The question of one ticket's Start, while it is open: `version` is the ticket's kept step's, which the press sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartAsk {
    key: String,
    title: String,
    version: String,
    /// The choice now: whether PR Watch goes the whole way.
    full: bool,
    /// Not drawn yet: Start takes the focus in its first frame only, so Tab can move off it.
    fresh: bool,
}

impl StartAsk {
    /// The question of `key` (its `title` is shown), open on `full`.
    pub fn new(key: &str, title: &str, version: &str, full: bool) -> Self {
        StartAsk {
            key: key.into(),
            title: title.into(),
            version: version.into(),
            full,
            fresh: true,
        }
    }

    /// Draws the question while one is open. Start closes it and gives back the press to send; Cancel, Escape and a click
    /// outside close it and send nothing.
    pub fn show(ctx: &Context, asking: &mut Option<StartAsk>) -> Option<CardAction> {
        let ask = asking.as_mut()?;
        let modal = Modal::new(Id::unique("prw-start-ask")).show(ctx, |ui| ask.body(ui));
        ask.fresh = false;
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::Cancel,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::Cancel => {
                *asking = None;
                None
            }
            Answer::Start => asking.take().map(|ask| CardAction::Ticket {
                key: ask.key,
                version: ask.version,
                press: TicketPress::Start {
                    full: Some(ask.full),
                },
            }),
        }
    }

    /// The question's body: its heading, the two choices, and the foot.
    fn body(&mut self, ui: &mut Ui) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Start {}", self.key)).font(semibold(theme::HEADING)));
            ui.label(RichText::new(format!("· {}", self.title)).color(t.muted));
        });
        ui.add_space(theme::SECTION_GAP);
        let indent = ui.spacing().icon_width + ui.spacing().icon_spacing;
        for (full, name, words) in CHOICES {
            ui.radio_value(
                &mut self.full,
                full,
                RichText::new(name).font(semibold(theme::BODY)),
            );
            ui.horizontal_top(|ui| {
                ui.add_space(indent);
                ui.add(egui::Label::new(RichText::new(words).color(t.muted)).wrap());
            });
            ui.add_space(theme::ROW_GAP);
        }
        ui.add_space(theme::SECTION_GAP);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let start = widgets::main_button(ui, "Start");
            if self.fresh {
                start.request_focus();
            }
            question::framed(ui);
            let cancel = ui.button("Cancel");
            match (start.clicked(), cancel.clicked()) {
                (true, _) => Answer::Start,
                (_, true) => Answer::Cancel,
                _ => Answer::Waiting,
            }
        })
        .inner
    }
}
