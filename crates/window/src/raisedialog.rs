use crate::prw::CardAction;
use crate::queuepress::QueuePress;
use crate::raise::{Cost, Raise};
use eframe::egui::{Context, Id, RichText, Ui};
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};

#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    No,
    Yes,
}

pub struct RaiseDialog;

impl RaiseDialog {
    pub fn show(ctx: &Context, raising: &mut Option<Raise>) -> Option<CardAction> {
        let ask = raising.as_ref()?;
        let modal =
            Dialog::modal(ctx, Id::unique("prw-raise-workers")).show(ctx, |ui| Self::body(ui, ask));
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::No,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::No => {
                *raising = None;
                None
            }
            Answer::Yes => raising.take().map(|ask| CardAction::Queue {
                press: QueuePress::Workers {
                    queue: ask.queue,
                    n: ask.n,
                    ack: true,
                },
            }),
        }
    }

    fn body(ui: &mut Ui, ask: &Raise) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
        ui.label(RichText::new(&ask.title).font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(&ask.sub).color(t.muted));
        for cost in &ask.costs {
            ui.add_space(theme::ROW_GAP);
            Self::cost(ui, cost, ask.least);
        }
        if ask.always {
            ui.add_space(theme::ROW_GAP);
            ui.label(
                RichText::new(format!("Past {} this asks every time.", ask.past)).color(t.muted),
            );
        }
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel")),
            presses: &[Press::main(&ask.yes)],
            first: false,
        };
        match foot.show(ui) {
            Pressed::Press(_) => Answer::Yes,
            Pressed::Cancel => Answer::No,
            Pressed::Waiting => Answer::Waiting,
        }
    }

    fn cost(ui: &mut Ui, cost: &Cost, least: u32) {
        let t = theme::tokens(ui.ctx());
        if let (Some(mb), Some(of)) = (cost.mb, cost.of) {
            ui.label(
                RichText::new(format!("Each review here used about {mb} MB on this Mac."))
                    .color(t.text),
            );
            ui.label(
                RichText::new(format!("The average of the last {of} {}.", cost.reviews))
                    .color(t.muted),
            );
        } else {
            ui.label(RichText::new("Each review here used: not known yet.").color(t.text));
            ui.label(
                RichText::new(format!("Fewer than {least} {} so far.", cost.reviews))
                    .color(t.muted),
            );
        }
    }
}
