use crate::prw::{CardAction, TicketPress};
use eframe::egui::{self, Context, Id, RichText, Ui};
use prw_types::StateVersion;
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Start,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartAsk {
    key: String,
    title: String,
    version: Option<StateVersion>,
    full: bool,
    fresh: bool,
}

impl StartAsk {
    pub fn new(key: &str, title: &str, version: Option<StateVersion>, full: bool) -> Self {
        StartAsk {
            key: key.into(),
            title: title.into(),
            version,
            full,
            fresh: true,
        }
    }

    pub fn show(ctx: &Context, asking: &mut Option<StartAsk>) -> Option<CardAction> {
        let ask = asking.as_mut()?;
        let modal = Dialog::modal(ctx, Id::unique("prw-start-ask")).show(ctx, |ui| ask.body(ui));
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

    fn body(&mut self, ui: &mut Ui) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Start {}", self.key)).font(semibold(theme::HEADING)));
            ui.label(RichText::new(format!("· {}", self.title)).color(t.muted));
        });
        ui.add_space(theme::SECTION_GAP);
        let indent = ui.spacing().icon_width + ui.spacing().icon_spacing;
        for (full, name, words) in CHOICES {
            ui.scope(|ui| {
                prw_ui::widgets::radio_ink(ui, self.full == full);
                ui.radio_value(
                    &mut self.full,
                    full,
                    RichText::new(name).font(semibold(theme::BODY)),
                );
            });
            ui.horizontal_top(|ui| {
                ui.add_space(indent);
                ui.add(egui::Label::new(RichText::new(words).color(t.muted)).wrap());
            });
            ui.add_space(theme::ROW_GAP);
        }
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel")),
            presses: &[Press::main("Start")],
            first: self.fresh,
        };
        match foot.show(ui) {
            Pressed::Press(_) => Answer::Start,
            Pressed::Cancel => Answer::Cancel,
            Pressed::Waiting => Answer::Waiting,
        }
    }
}
