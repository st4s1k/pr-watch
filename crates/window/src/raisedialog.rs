// The question before a raise of a queue's workers, in a dialog over the window: "Add another PR review worker?", how many
// reviews would run at the same time, what a worker cost on this Mac, and Cancel and the yes. Each worker is one more Claude
// session using your usage at once. `prw` words all of it; Escape, a click outside and Cancel change nothing, and the yes sends
// the raise again with its `ack`.
use crate::prw::Prw;
use crate::queuepress::{Cost, QueuePress, Raise};
use eframe::egui::{Align, Context, Id, Layout, Modal, RichText, Ui};
use prw_ui::question;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;

/// What the person answered this frame.
#[derive(PartialEq, Eq)]
enum Answer {
    Waiting,
    No,
    Yes,
}

/// The dialog over the queue's presses.
pub struct RaiseDialog;

impl RaiseDialog {
    /// Draws the question while a raise waits for its answer; the yes sends the raise again.
    pub fn show(ctx: &Context, press: &mut QueuePress, prw: &dyn Prw) {
        let Some(ask) = press.raising.as_ref() else {
            return;
        };
        let modal = Modal::new(Id::unique("prw-raise-workers")).show(ctx, |ui| Self::body(ui, ask));
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::No,
            answer => answer,
        };
        match answer {
            Answer::Waiting => {}
            Answer::No => press.raise_no(),
            Answer::Yes => press.raise_yes(prw),
        }
    }

    fn body(ui: &mut Ui, ask: &Raise) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(theme::DIALOG_WIDTH);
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
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let yes = widgets::main_button(ui, &ask.yes);
            question::framed(ui);
            let cancel = ui.button("Cancel");
            match (yes.clicked(), cancel.clicked()) {
                (true, _) => Answer::Yes,
                (_, true) => Answer::No,
                _ => Answer::Waiting,
            }
        })
        .inner
    }

    /// What a review here used: the average of the last ones, or that too few ran to say.
    fn cost(ui: &mut Ui, cost: &Cost, least: u32) {
        let t = theme::tokens(ui.ctx());
        match (cost.mb, cost.of) {
            (Some(mb), Some(of)) => {
                ui.label(
                    RichText::new(format!("Each review here used about {mb} MB on this Mac."))
                        .color(t.text),
                );
                ui.label(
                    RichText::new(format!("The average of the last {of} {}.", cost.reviews))
                        .color(t.muted),
                );
            }
            _ => {
                ui.label(RichText::new("Each review here used: not known yet.").color(t.text));
                ui.label(
                    RichText::new(format!("Fewer than {least} {} so far.", cost.reviews))
                        .color(t.muted),
                );
            }
        }
    }
}
