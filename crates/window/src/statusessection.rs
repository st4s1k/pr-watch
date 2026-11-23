// The line under Jira moves, drawn: what was read and when, in red why the last read failed, and Read again.
use crate::statuses::StatusesState;
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::Ui;
use prw_ui::theme;
use prw_ui::widgets;

/// The statuses line over its state.
pub struct StatusesSection<'a> {
    pub state: &'a StatusesState,
}

impl StatusesSection<'_> {
    pub fn ui(&self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(answer) = self.state.feed.answer.as_ref() else {
            match &self.state.feed.failed {
                Some(why) => toolparts::red(ui, why),
                None => toolparts::muted(ui, "Reading…"),
            }
            return;
        };
        if !answer.error.is_empty() {
            toolparts::red(ui, &answer.error);
            ui.add_space(theme::ROW_GAP);
        }
        ui.horizontal_wrapped(|ui| {
            toolparts::muted(ui, &answer.line);
            let reading = self.state.is_reading();
            ui.add_enabled_ui(!reading, |ui| {
                if widgets::link(ui, if reading { "Reading…" } else { "Read again" }, false)
                    .clicked()
                {
                    asks.push(ToolAsk::StatusesAgain);
                }
            });
        });
    }
}
